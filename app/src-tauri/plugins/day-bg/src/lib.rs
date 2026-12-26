//! «Доска» без окна на Android: напоминания с кнопками, пять виджетов и строка ввода поверх главного экрана.
//!
//! Всё это работает в отдельном процессе «:day», когда «Доска» закрыта. Что показать, считает ядро (`doska_core::remind` и
//! `glance`): Kotlin-часть (папка `android`) спрашивает его через kit (`Bg.call`), а отвечает `nowindow.rs` приложения.
//! Здесь — связь окна «Доски» с этим процессом: сказать, что записи поменялись, спросить разрешения, узнать, какую страницу
//! просили открыть. На компьютере модуль ничего не делает: там напоминания и быстрый ввод — у самого приложения.

use serde::{Deserialize, Serialize};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

/// Событие для экрана: по нажатию на виджет или уведомление просят открыть страницу ([`DayBg::opened`]).
pub const OPENED: &str = "opened";
/// Событие для экрана: записи поменяли без окна — пусть перечитает.
pub const CHANGED: &str = "changed";

#[cfg(target_os = "android")]
pub struct DayBg<R: Runtime>(tauri::plugin::PluginHandle<R>);

#[cfg(not(target_os = "android"))]
pub struct DayBg<R: Runtime>(std::marker::PhantomData<fn() -> R>);

/// Что разрешает телефон и какие виджеты стоят.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    /// Уведомления разрешены.
    pub allowed: bool,
    /// Можно будить точно в срок.
    pub exact: bool,
    /// Телефон не ограничивает «Доску» ради батареи.
    pub free: bool,
    /// Производитель: у некоторых фон закрывают ещё и свои настройки.
    pub maker: String,
    /// Главный экран умеет ставить виджеты по просьбе приложения.
    pub pins: bool,
    pub widgets: Vec<String>,
}

/// Страница, которую просили открыть: день («2026-12-25» или пусто) и что на ней — `week`, `left`, `sets`, `habits`,
/// `stats_week`, `stats_month`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opened {
    pub day: String,
    pub what: String,
}

type Res<T> = Result<T, String>;

#[cfg_attr(not(target_os = "android"), allow(unused_variables))]
impl<R: Runtime> DayBg<R> {
    #[cfg(target_os = "android")]
    fn run<T: serde::de::DeserializeOwned>(&self, command: &str, args: serde_json::Value) -> Res<T> {
        self.0.run_mobile_plugin(command, args).map_err(|e| e.to_string())
    }

    #[cfg(not(target_os = "android"))]
    fn run<T: serde::de::DeserializeOwned>(&self, command: &str, args: serde_json::Value) -> Res<T> {
        Err("это есть только на телефоне".into())
    }

    /// Записи или вид поменялись: пересчитать напоминания и перерисовать виджеты. `why` — как у `doska_core::remind::Why`.
    pub fn refresh(&self, why: &str) -> Res<()> {
        self.run::<serde_json::Value>("refresh", serde_json::json!({ "why": why })).map(|_| ())
    }

    pub fn status(&self) -> Res<Status> {
        self.run("status", serde_json::json!({}))
    }

    /// Спросить разрешение на уведомления; `insist` — а если телефон больше не спрашивает, открыть его настройки.
    pub fn ask(&self, insist: bool) -> Res<Status> {
        self.run::<serde_json::Value>("ask", serde_json::json!({ "insist": insist }))?;
        self.status()
    }

    /// Открыть настройки телефона: `notices`, `exact`, `battery`.
    pub fn settings(&self, name: &str) -> Res<()> {
        self.run::<serde_json::Value>("settings", serde_json::json!({ "name": name })).map(|_| ())
    }

    /// Поставить виджет на главный экран.
    pub fn pin(&self, name: &str) -> Res<()> {
        self.run::<serde_json::Value>("pin", serde_json::json!({ "name": name })).map(|_| ())
    }

    /// Что просили открыть; второй раз — уже ничего.
    pub fn opened(&self) -> Res<Opened> {
        self.run("opened", serde_json::json!({}))
    }
}

pub trait DayBgExt<R: Runtime> {
    fn day_bg(&self) -> &DayBg<R>;
}

impl<R: Runtime, T: Manager<R>> DayBgExt<R> for T {
    fn day_bg(&self) -> &DayBg<R> {
        self.state::<DayBg<R>>().inner()
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("doska-day")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            let bg = {
                use tauri::ipc::Channel;
                use tauri::Emitter;
                #[derive(Serialize)]
                struct Watch {
                    handler: Channel,
                }
                #[derive(Deserialize)]
                struct Told {
                    event: String,
                }
                let handle = api.register_android_plugin("io.github.primusfixer.doska.day", "DayPlugin")?;
                let app = app.clone();
                let handler = Channel::new(move |body| {
                    let told: Told = body.deserialize()?;
                    let _ = app.emit(if told.event == OPENED { OPENED } else { CHANGED }, ());
                    Ok(())
                });
                handle.run_mobile_plugin::<serde_json::Value>("watch", Watch { handler })?;
                DayBg(handle)
            };
            #[cfg(not(target_os = "android"))]
            let bg = {
                let _ = api;
                DayBg::<R>(std::marker::PhantomData)
            };
            app.manage(bg);
            Ok(())
        })
        .build()
}
