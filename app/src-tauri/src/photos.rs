//! Фото к строкам: команды экранов. Снимок уменьшает экран, хранит ядро (`doska_core::photos`), а здесь он выходит наружу:
//! на компьютере — файлом в «Загрузки», на телефоне — через «Поделиться» (модуль kit `kit-media`).

use crate::day::{act, Done};
use crate::{err, ring, AppState, Res};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use doska_core::photos::{self, NewPhoto};
use serde::Deserialize;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

/// Новое фото с экрана: оба снимка — JPEG в base64.
#[derive(Deserialize)]
pub struct Sent {
    id: String,
    data: String,
    small: String,
    w: u32,
    h: u32,
}

impl Sent {
    pub fn open(&self) -> Res<NewPhoto> {
        let bytes = |s: &str| BASE64.decode(s).map_err(|_| "снимок повреждён".to_string());
        Ok(NewPhoto { id: self.id.clone(), full: bytes(&self.data)?, small: bytes(&self.small)?, w: self.w, h: self.h })
    }
}

#[tauri::command(async)]
pub fn photo_add(state: State<'_, AppState>, line: String, photo: Sent, session: Option<String>) -> Res<Done> {
    let photo = photo.open()?;
    act(&state, session.as_deref(), |d| d.photo_add(&line, &photo))
}

#[tauri::command(async)]
pub fn photo_remove(state: State<'_, AppState>, line: String, id: String) -> Res<Done> {
    act(&state, None, |d| d.photo_remove(&line, &id))
}

/// Снимок по номеру вложения — адресом `data:`; `null` — ещё не пришёл с другого устройства.
#[tauri::command(async)]
pub fn blob_url(state: State<'_, AppState>, id: String) -> Res<Option<String>> {
    Ok(state.store()?.blob(&id).map_err(err)?.map(|(mime, data)| format!("data:{mime};base64,{}", BASE64.encode(data))))
}

/// На компьютере сохраняет снимок в «Загрузки» и говорит как, на телефоне открывает «Поделиться» и молчит.
#[tauri::command(async)]
pub fn photo_share(app: AppHandle, state: State<'_, AppState>, id: String, name: String) -> Res<String> {
    let (mime, data) = state.store()?.blob(&id).map_err(err)?.ok_or("Снимок ещё не пришёл с другого устройства")?;
    #[cfg(mobile)]
    return app.state::<tauri_plugin_kit_media::Media<tauri::Wry>>().share(&format!("{name}.jpg"), &mime, &data).map(|_| String::new());
    #[cfg(desktop)]
    {
        use tauri_plugin_opener::OpenerExt;
        let _ = mime;
        let dir = app.path().download_dir().map_err(|_| "Не найдена папка «Загрузки»".to_string())?;
        let path = save(&dir, &name, &data).map_err(|e| format!("Снимок не сохранился: {e}"))?;
        let _ = app.opener().reveal_item_in_dir(&path);
        Ok(format!("Сохранено в «Загрузки»: {}", path.file_name().unwrap_or_default().to_string_lossy()))
    }
}

/// Кладёт файл под свободным именем: «Щит в подвале.jpg», «Щит в подвале (2).jpg».
#[cfg_attr(mobile, allow(dead_code))]
fn save(dir: &std::path::Path, name: &str, data: &[u8]) -> std::io::Result<std::path::PathBuf> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let name = file_name(name);
    for n in 1.. {
        let path = dir.join(if n == 1 { format!("{name}.jpg") } else { format!("{name} ({n}).jpg") });
        // Файл с таким именем уже есть — он остаётся, как был.
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => return f.write_all(data).map(|_| path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

/// Имя файла из текста дела: без знаков, которых Windows не разрешает, и не длиннее, чем удобно читать.
fn file_name(text: &str) -> String {
    let clean: String = text.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let short: String = clean.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    let name = short.trim_matches(['.', ' ']);
    // «CON», «NUL», «COM1» — имена устройств, файлов с ними Windows не создаёт.
    let upper = name.to_ascii_uppercase();
    let device = match upper.strip_prefix("COM").or(upper.strip_prefix("LPT")) {
        Some(n) => n.len() == 1 && n.bytes().all(|b| b.is_ascii_digit()),
        None => matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL"),
    };
    if name.is_empty() || device { format!("Фото {name}").trim_end().to_string() } else { name.to_string() }
}

/// Чистка ненужных снимков — вскоре после запуска, чтобы ему не мешать, и дальше раз в сутки: на компьютере «Доска» работает
/// неделями.
pub fn start(app: AppHandle) {
    std::thread::Builder::new()
        .name("photos".into())
        .spawn(move || {
            let mut wait = Duration::from_secs(40);
            loop {
                std::thread::sleep(wait);
                wait = Duration::from_secs(24 * 3600);
                let state = app.state::<AppState>();
                let done = ring::raw(&state).and_then(|mut st| {
                    let clock = ring::clock(&state, &st);
                    photos::sweep(&mut st, &clock)
                });
                if let Err(e) = done {
                    eprintln!("чистка снимков: {e}");
                }
            }
        })
        .map(|_| ())
        .unwrap_or_else(|e| eprintln!("чистка снимков не запустилась: {e}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_photo_never_replaces_a_file() {
        let dir = std::env::temp_dir().join(format!("doska-photos-{}", doska_core::new_id().unwrap()));
        let names: Vec<String> = ["Щит: «ВРУ-1»?", "Щит: «ВРУ-1»?"].iter().map(|n| save(&dir, n, b"1").unwrap().file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["Щит «ВРУ-1».jpg", "Щит «ВРУ-1» (2).jpg"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_name_comes_from_the_line() {
        for (text, name) in [("Акт 12/3 от 25.12.", "Акт 12 3 от 25.12"), ("  ", "Фото"), ("...", "Фото"), ("con", "Фото con"), ("Com1", "Фото Com1"), ("comb", "comb"), ("../../x", "x")] {
            assert_eq!(file_name(text), name, "{text}");
        }
        assert_eq!(file_name(&"слово ".repeat(40)).chars().count(), 80);
    }
}
