"""«Доска» на настоящей Windows: установка, уведомления с кнопками, работа без окна, окошко быстрого ввода, удаление.

    python tests/device/windows.py doska-setup.exe

Нужны пакеты playwright, comtypes, uiautomation и pillow. «Доска» ставится установщиком и запускается своим ярлыком — как у
человека. С её экраном проверка говорит через отладку WebView2, кнопки уведомлений нажимает и мышью, и так, как их нажатие
передаёт Windows, — через COM. Снимки — в tests/device/shots.
"""

import ctypes
import datetime
import json
import os
import re
import subprocess
import sys
import threading
import time
import urllib.request
import winreg
from ctypes import wintypes

import comtypes
import comtypes.client
from comtypes import COMMETHOD, GUID, HRESULT, IUnknown
from PIL import ImageGrab
from playwright.sync_api import sync_playwright

APP_ID = "io.github.primusfixer.doska"
DEBUG = "--remote-debugging-port=9222"
HERE = os.path.dirname(os.path.abspath(__file__))
SHOTS = os.path.join(HERE, "shots")
TEMP = os.environ["TEMP"]
LOG = os.path.join(TEMP, "doska.log")
user32 = ctypes.windll.user32
passed, failed = 0, []
if sys.stdout:
    sys.stdout.reconfigure(encoding="utf-8")


def shot(name):
    os.makedirs(SHOTS, exist_ok=True)
    try:
        ImageGrab.grab().save(os.path.join(SHOTS, f"{name}.png"))
    except OSError as e:
        print("снимок не получился:", e)


def check(name, good, info=""):
    global passed
    if good:
        passed += 1
        print(f"✓ {name}", flush=True)
    else:
        failed.append(name)
        print(f"✗ {name} → {info}", flush=True)
        shot(f"нет-{len(failed)}")
    return bool(good)


def step(name):
    print(f"\n— {name}", flush=True)


def until(f, secs=15, every=0.3):
    end = time.time() + secs
    while True:
        try:
            got = f()
        except Exception:  # noqa: BLE001 — окно открывается, страница перезагружается
            got = None
        if got or time.time() > end:
            return got
        time.sleep(every)


# ---------- Кто запускает ----------
#
# На сервере GitHub всё, даже Проводник, работает от администратора, а отладку WebView2 у программ администратора не включить.
# Поэтому «Доска» под отладкой запускается с правами обычного пользователя, а как настоящий человек — ярлыком через Проводник.


class Startup(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("reserved", wintypes.LPWSTR), ("desktop", wintypes.LPWSTR), ("title", wintypes.LPWSTR), ("numbers", wintypes.DWORD * 8), ("show", wintypes.WORD), ("size", wintypes.WORD), ("bytes", ctypes.c_void_p), ("std", wintypes.HANDLE * 3)]


class Process(ctypes.Structure):
    _fields_ = [("process", wintypes.HANDLE), ("thread", wintypes.HANDLE), ("pid", wintypes.DWORD), ("tid", wintypes.DWORD)]


class Label(ctypes.Structure):
    _fields_ = [("sid", ctypes.c_void_p), ("attributes", wintypes.DWORD)]


def as_user(args, wait=None, **env):
    """Запускает программу с правами обычного пользователя, а не администратора, как сервер GitHub: так её запускает человек.
    С `wait` ждёт столько секунд и возвращает код выхода, без него — номер процесса."""
    adv, ker = ctypes.WinDLL("advapi32", use_last_error=True), ctypes.WinDLL("kernel32", use_last_error=True)

    def done(ok):
        if not ok:
            raise ctypes.WinError(ctypes.get_last_error())

    level, token, sid = wintypes.HANDLE(), wintypes.HANDLE(), ctypes.c_void_p()
    done(adv.SaferCreateLevel(2, 0x20000, 1, ctypes.byref(level), None))
    done(adv.SaferComputeTokenFromLevel(level, None, ctypes.byref(token), 0, None))
    # Средний уровень доверия — как у всего, что запущено без «от имени администратора».
    done(adv.ConvertStringSidToSidW("S-1-16-8192", ctypes.byref(sid)))
    label = Label(sid, 0x20)
    done(adv.SetTokenInformation(token, 25, ctypes.byref(label), ctypes.sizeof(label)))
    block = "".join(f"{k}={v}\0" for k, v in sorted({**os.environ, **env}.items(), key=lambda x: x[0].upper())) + "\0"
    start, made = Startup(), Process()
    start.cb = ctypes.sizeof(start)
    line = ctypes.create_unicode_buffer(" ".join(args) if args[0] == "cmd" else subprocess.list2cmdline(args))
    done(adv.CreateProcessAsUserW(token, None, line, None, None, False, 0x400, ctypes.create_unicode_buffer(block, len(block)), None, ctypes.byref(start), ctypes.byref(made)))
    if wait is None:
        return made.pid
    ker.WaitForSingleObject(made.process, wait * 1000)
    code = wintypes.DWORD()
    ker.GetExitCodeProcess(made.process, ctypes.byref(code))
    return code.value


def pids(name):
    out = subprocess.run(["tasklist", "/FO", "CSV", "/NH", "/FI", f"IMAGENAME eq {name}"], capture_output=True, text=True, errors="replace").stdout
    return [int(x) for x in re.findall(r'^"[^"]+","(\d+)"', out, re.M)]


def by_shell(target):
    """Запускает так, как двойное нажатие в Проводнике."""
    subprocess.run(["explorer.exe", target])


def link(name, target, args=""):
    """Ярлык: через него Проводник запускает и с аргументами."""
    path = os.path.join(TEMP, f"{name}.lnk")
    s = comtypes.client.CreateObject("WScript.Shell", dynamic=True).CreateShortcut(path)
    s.TargetPath, s.Arguments, s.WorkingDirectory = target, args, TEMP
    s.Save()
    return path


# ---------- Окна и клавиши ----------


def window(title):
    """Окно «Доски» с таким началом заголовка: (номер, видно ли, на переднем ли плане)."""
    found = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(h, _):
        text = ctypes.create_unicode_buffer(200)
        user32.GetWindowTextW(h, text, 200)
        if text.value.startswith(title):
            found.append(h)
        return True

    user32.EnumWindows(each, 0)
    seen = [h for h in found if user32.IsWindowVisible(h)]
    h = (seen or found or [None])[0]
    return h, bool(seen), h is not None and user32.GetForegroundWindow() == h


def visible(title):
    return window(title)[1]


def places():
    """Где главное окно и сколько места на экране, кроме панели задач."""
    r, area = wintypes.RECT(), wintypes.RECT()
    user32.GetWindowRect(window("Доска")[0], ctypes.byref(r))
    user32.SystemParametersInfoW(0x30, 0, ctypes.byref(area), 0)
    return [(x.left, x.top, x.right, x.bottom) for x in (r, area)]


class Mode(ctypes.Structure):
    _fields_ = [("name", wintypes.WCHAR * 32), ("versions", wintypes.WORD * 2), ("size", wintypes.WORD), ("extra", wintypes.WORD), ("fields", wintypes.DWORD), ("place", wintypes.DWORD * 4), ("print", wintypes.SHORT * 5), ("form", wintypes.WCHAR * 32), ("pixels", wintypes.WORD), ("bits", wintypes.DWORD), ("width", wintypes.DWORD), ("height", wintypes.DWORD), ("rest", wintypes.DWORD * 10)]


def bigger(width, height):
    """Экран побольше: на 1024 × 768 не видно, посередине ли окно."""
    m = Mode()
    m.size, m.fields, m.width, m.height = ctypes.sizeof(Mode), 0x80000 | 0x100000, width, height
    if user32.ChangeDisplaySettingsW(ctypes.byref(m), 0):
        print("  экран прежний")
    time.sleep(2)


KEYS = {"ctrl": 0x11, "alt": 0x12, "enter": 0x0D, "esc": 0x1B, "d": 0x44, "t": 0x54, "w": 0x57, "z": 0x5A, "/": 0xBF}


def press(*names):
    # С местом на клавиатуре: по нему «Доска» и узнаёт клавиши — в любой раскладке.
    place = lambda n: user32.MapVirtualKeyW(KEYS[n], 0)  # noqa: E731
    for n in names:
        user32.keybd_event(KEYS[n], place(n), 0, 0)
    for n in reversed(names):
        user32.keybd_event(KEYS[n], place(n), 2, 0)
    time.sleep(0.4)


class Input(ctypes.Structure):
    class Key(ctypes.Structure):
        _fields_ = [("vk", wintypes.WORD), ("scan", wintypes.WORD), ("flags", wintypes.DWORD), ("time", wintypes.DWORD), ("extra", ctypes.c_void_p), ("pad", ctypes.c_byte * 8)]

    _fields_ = [("type", wintypes.DWORD), ("key", Key)]


def type_(text):
    """Печатает в то окно, которое сейчас впереди."""
    for ch in text:
        for flags in (4, 4 | 2):
            i = Input(1, Input.Key(0, ord(ch), flags, 0, None))
            user32.SendInput(1, ctypes.byref(i), ctypes.sizeof(Input))
        time.sleep(0.03)


# ---------- Уведомления ----------


def toasts():
    """Уведомления «Доски» в центре уведомлений: метка → разметка."""
    script = f"""
[Console]::OutputEncoding = [Text.Encoding]::UTF8
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
$all = [Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory('{APP_ID}')
@($all | ForEach-Object {{ @{{ tag = $_.Tag; xml = $_.Content.GetXml() }} }}) | ConvertTo-Json -Compress
"""
    r = subprocess.run(["powershell", "-NoProfile", "-Command", script], capture_output=True)
    out = r.stdout.decode("utf-8", "replace").strip()
    if not out:
        if r.stderr:
            print("  уведомления не читаются:", r.stderr.decode("utf-8", "replace")[:300])
        return {}
    got = json.loads(out)
    return {t["tag"]: t["xml"] for t in (got if isinstance(got, list) else [got])}


def words(xml):
    return [x.replace("\xa0", " ") for x in re.findall(r"<text>(.*?)</text>", xml, re.S)]


class Callback(IUnknown):
    _iid_ = GUID("{53E31837-6600-4A81-9395-75CFFE746F94}")
    _methods_ = [COMMETHOD([], HRESULT, "Activate", (["in"], ctypes.c_wchar_p, "app"), (["in"], ctypes.c_wchar_p, "args"), (["in"], ctypes.c_void_p, "data"), (["in"], ctypes.c_ulong, "count"))]


def registry(path, name=""):
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path) as k:
        return winreg.QueryValueEx(k, name)[0]


def known(path):
    try:
        winreg.CloseKey(winreg.OpenKey(winreg.HKEY_CURRENT_USER, path))
        return True
    except OSError:
        return False


def activate(clsid, args):
    """Нажатие на уведомление — так, как его передаёт Windows: через COM, от обычного пользователя."""
    code = as_user([sys.executable, os.path.abspath(__file__), "--нажать", clsid, args], wait=60)
    if code:
        print(f"  COM: код {code:#x}", flush=True)
    return code == 0


def press_toast(clsid, args):
    server = comtypes.CoCreateInstance(GUID(clsid), interface=Callback, clsctx=comtypes.CLSCTX_LOCAL_SERVER)
    server.Activate(APP_ID, args, None, 0)


def events():
    """Что Windows записала об уведомлениях и COM за последнюю минуту."""
    script = """
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$since = (Get-Date).AddSeconds(-60)
foreach ($log in 'System', 'Application', 'Microsoft-Windows-PushNotification-Platform/Operational') {
  Get-WinEvent -FilterHashtable @{ LogName = $log; StartTime = $since } -MaxEvents 40 -ErrorAction SilentlyContinue |
    Where-Object { $_.ProviderName -match 'COM|PushNotification|Immersive|Error' } |
    ForEach-Object { '{0:HH:mm:ss} {1} {2} {3}' -f $_.TimeCreated, $_.ProviderName, $_.Id, ($_.Message -replace '\\s+', ' ') }
}"""
    out = subprocess.run(["powershell", "-NoProfile", "-Command", script], capture_output=True).stdout.decode("utf-8", "replace")
    print("  журнал Windows:\n" + "\n".join("    " + x[:300] for x in out.splitlines()))


# ---------- «Доска» ----------


class Doska:
    def __init__(self, exe, icon):
        self.exe, self.icon, self.pw = exe, icon, sync_playwright().start()

    def start(self):
        since = time.time()
        # Через cmd: так ошибки «Доски» попадают в файл.
        as_user(["cmd", "/s", "/c", f'""{self.exe}" 2>> "{LOG}""'], WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=DEBUG)
        until(lambda: visible("Доска"), 40, 0.05)
        seen = time.time() - since
        self.connect()
        print(f"  окно — через {seen:.1f} с, страница — через {time.time() - since:.1f} с", flush=True)

    def connect(self):
        """Ждёт оба экрана: главный и — чуть позже — окошко быстрого ввода."""

        def targets():
            all_ = json.loads(urllib.request.urlopen("http://127.0.0.1:9222/json", timeout=3).read())
            urls = [t["url"] for t in all_ if t["type"] == "page"]
            return any("#quick" in u for u in urls) and any("tauri.localhost" in u and "#quick" not in u for u in urls)

        until(targets, 60)
        self.browser = self.pw.chromium.connect_over_cdp("http://127.0.0.1:9222")
        pages = [p for c in self.browser.contexts for p in c.pages]
        self.quick = next(p for p in pages if "#quick" in p.url)
        self.main = next(p for p in pages if p is not self.quick)
        self.main.wait_for_selector(".datehead", state="attached", timeout=30000)

    def call(self, command, page=None, **args):
        return (page or self.main).evaluate("([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a)", [command, args])

    def write(self, text, pen="own"):
        id_, day = os.urandom(8).hex(), self.today()
        how = {"was": None, "skip": [], "pen": pen, "guess": False, "typing": False}
        done = self.call("line_write", line={"id": id_, "text": text, "new": {"id": id_, "day": day, "ink": pen}, "next": False, "how": how}, session=None)
        return done["line"] or id_

    def today(self):
        return self.call("now", zone=None)["day"]

    def lines(self, day=None):
        p = self.call("pages", days=[day or self.today()])[0]
        return [x for x in p["spans"] + p["top"] + p["rest"] if not x["moved"]]

    def line(self, id_):
        return self.call("line", id=id_)

    def kill(self):
        try:
            self.browser.close()
        except Exception:  # noqa: BLE001 — уже закрыт или не открывался
            pass
        kill()
        until(lambda: not running(), 5)
        time.sleep(1)


def soon():
    """Ближайшая минута, до которой точно успеть записать дело: записанное задним числом не звонит."""
    return (datetime.datetime.now() + datetime.timedelta(seconds=75)).strftime("%H:%M")


def install(setup):
    """Ставит «Доску», как человек, но молча; возвращает программу и ярлык из меню «Пуск»."""
    step("Установка")
    by_shell(link("setup", os.path.abspath(setup), "/S"))
    exe = os.path.join(os.environ["LOCALAPPDATA"], "Doska", "doska.exe")
    menu = os.path.join(os.environ["APPDATA"], "Microsoft", "Windows", "Start Menu", "Programs")
    icon = until(lambda: next(os.path.join(d, f) for d, _, files in os.walk(menu) for f in files if f == "Doska.lnk"), 120, 1)
    check("поставлена", os.path.exists(exe) and icon, (os.path.exists(exe), icon))
    until(lambda: not pids(os.path.basename(setup)), 30)
    return exe, icon


def mouse(app):
    """Без отладки, клавишами и мышью: дело — в окошко быстрого ввода, ответ — кнопкой уведомления на экране."""
    step("Как у человека: ярлык, клавиши, мышь")
    by_shell(app.icon)
    check("открылась ярлыком", until(lambda: visible("Доска"), 40))
    r, area = places()
    check("окно не больше экрана", r[0] >= area[0] and r[1] >= area[1] and r[2] <= area[2] and r[3] <= area[3], (r, area))
    # Окошко быстрого ввода открывается чуть позже главного.
    time.sleep(5)
    shot("00-ярлык")
    at = soon()
    press("ctrl", "alt", "d")
    until(lambda: window("Новое дело")[2], 5)
    type_(f"в {at} Полить цветы")
    time.sleep(0.7)
    shot("00-ввод")
    press("enter")
    check("напоминание пришло", until(lambda: any("Полить цветы" in t for t in toasts().values()), 90, 1), toasts())
    time.sleep(1)
    shot("00-напоминание")
    check("оно на экране, кнопка нажимается", click("Сделано"))
    good = until(lambda: (t := toasts().get("said")) and words(t) == ["Сделано", "Полить цветы"], 10)
    if not check("«Доска» ответила: сделано", good, toasts()):
        events()
    app.kill()


def uninstall(app):
    step("Удаление")
    by_shell(link("remove", os.path.join(os.path.dirname(app.exe), "uninstall.exe"), "/S"))
    check("программы нет", until(lambda: not os.path.exists(app.exe), 60, 1))
    clsid = r"Software\Classes\CLSID\{75d29b27-9ba8-442b-b32e-39ebfa8fa891}"
    check("в реестре следов нет", until(lambda: not known(clsid) and not known(rf"Software\Classes\AppUserModelId\{APP_ID}"), 15))


def main(setup):
    print("Windows", sys.getwindowsversion(), "экран", ImageGrab.grab().size)
    app = Doska(*install(setup))
    mouse(app)
    bigger(1920, 1080)
    app.start()
    step("Запуск")
    check("«Доска» открылась", visible("Доска"))
    r, area = places()
    check("окно — посередине экрана", all(abs((r[i] + r[i + 2]) - (area[i] + area[i + 2])) <= 16 for i in (0, 1)), (r, area))
    shot("01-доска")
    where = lambda: app.main.locator(".navitem.on").first.inner_text().strip()  # noqa: E731
    press("w")
    check("клавиши действуют сразу после запуска", until(lambda: where() == "Неделя", 4), where())
    press("t")
    until(lambda: where() == "Сегодня", 4)
    clsid = registry(rf"Software\Classes\AppUserModelId\{APP_ID}", "CustomActivator")
    check("имя в реестре — «Доска»", registry(rf"Software\Classes\AppUserModelId\{APP_ID}", "DisplayName") == "Доска")
    server = registry(rf"Software\Classes\CLSID\{clsid}\LocalServer32")
    check("как запустить — записано", app.exe.lower() in server.lower() and server.endswith("--hidden"), server)

    step("Быстрый ввод")
    check("окошко спрятано", not visible("Новое дело"))
    press("ctrl", "alt", "d")
    check("сочетание клавиш его показывает", until(lambda: visible("Новое дело"), 5))
    check("и оно впереди", until(lambda: window("Новое дело")[2], 3), window("Новое дело"))
    type_("завтра в 15 созвон")
    time.sleep(1)
    tags = [t.replace("\xa0", " ") for t in app.quick.locator(".got .tag > span:first-child").all_inner_texts()]
    check("напечатанное попало в него и понято", tags[1:] == ["15:00", "рабочее"], app.quick.locator(".quick").inner_text())
    r = wintypes.RECT()
    user32.GetClientRect(window("Новое дело")[0], ctypes.byref(r))
    want, scale = app.quick.evaluate("[document.querySelector('.quick').getBoundingClientRect().height, devicePixelRatio]")
    check("высота окошка — по содержимому", abs(r.bottom - want * scale) <= 2 * scale, (r.right, r.bottom, want, scale))
    shot("02-быстрый-ввод")
    press("enter")
    check("сказано, куда записано", "Записано: завтра, 15:00, рабочее" in app.quick.locator(".quick-got").inner_text().replace("\xa0", " "), app.quick.locator(".quick-got").inner_text())
    check("окошко спряталось само", until(lambda: not visible("Новое дело"), 5))
    tomorrow = (datetime.date.fromisoformat(app.today()) + datetime.timedelta(1)).isoformat()
    check("дело на завтрашней странице", [(x["text"], x["time"], x["ink"]) for x in app.lines(tomorrow)] == [("созвон", "15:00", "work")], app.lines(tomorrow))
    press("ctrl", "alt", "d")
    until(lambda: window("Новое дело")[2], 4)
    type_("каток")
    press("esc")
    check("Esc прячет", until(lambda: not visible("Новое дело"), 3))
    press("ctrl", "alt", "d")
    until(lambda: window("Новое дело")[2], 4)
    check("недописанное осталось", app.quick.locator(".quick-text").input_value() == "каток", app.quick.locator(".quick-text").input_value())
    press("enter")
    check("главное окно перечитало страницу само", until(lambda: "каток" in app.main.locator(".leaf .rows").first.inner_text(), 5), app.main.locator(".leaf .rows").first.inner_text())
    until(lambda: not visible("Новое дело"), 5)

    step("Поиск и наборы")
    press("/")
    check("«/» открывает поиск", until(lambda: where() == "Поиск", 4), where())
    type_("cjpdjy")
    line = app.main.locator(".fline .t").first
    check("нашлось, хотя раскладка не та", until(lambda: line.inner_text() == "созвон", 6), app.main.locator(".searchbox").inner_text())
    shot("02-поиск")
    press("enter")
    check("Enter открывает его страницу и подсвечивает строку", until(lambda: app.main.locator(".entry.flash .t").first.inner_text() == "созвон", 5), app.main.locator(".date").first.inner_text())
    app.main.locator(".navitem", has_text="Когда-нибудь").click()
    app.main.locator(".seg button", has_text="Наборы").click()
    app.main.locator(".set .btn", has_text="Поставить").first.click()
    app.main.locator(".sheet [aria-label='Следующий месяц']").click()
    for n in (12, 14):
        app.main.locator(".sheet .md:not(.other)").nth(n - 1).click()
    plan = lambda: app.main.locator(".setplan").inner_text().replace("\xa0", " ")  # noqa: E731
    check("видно, что куда встанет", until(lambda: "12–14 янв" in plan() and "пт, 15 янв" in plan(), 5), plan())
    shot("02-набор")
    app.main.locator(".sheet .btn.primary").click()
    week = lambda: app.main.locator(".weekpage").inner_text()  # noqa: E731
    check("набор поставлен, открыта его неделя", until(lambda: "Командировка" in week() and "Отчёт по командировке" in week(), 6))
    press("ctrl", "z")
    check("Ctrl+Z убирает его целиком", until(lambda: "омандировк" not in week(), 6), week())
    press("t")

    step("Уведомления")
    app.call("reminder_test", secs=2)
    test = until(lambda: toasts().get("test"), 12)
    check("пробное напоминание пришло", test and "Напоминания работают" in words(test), toasts())
    shot("03-пробное")
    at = soon()
    id_ = app.write(f"в {at} Забрать посылку")
    app.call("line_change", id=id_, patch={"note": "Пункт выдачи на углу"}, next=False, session=None)
    rung = until(lambda: toasts().get(id_), 90, 1)
    print("  ", datetime.datetime.now().strftime("%H:%M:%S"), "ждали", at)
    check("напоминание пришло в срок", rung and words(rung) == ["Забрать посылку", f"Сегодня в {at.lstrip('0')}. Пункт выдачи на углу"], rung)
    time.sleep(1)
    shot("04-напоминание")
    activate(clsid, f"done|{id_}|{app.today()}")
    check("«Сделано»: дело отмечено", until(lambda: app.line(id_)["state"] == "done", 8), app.line(id_))
    said = until(lambda: toasts().get("said"), 6)
    check("вместо него — ответ: что сделано", said and words(said) == ["Сделано", "Забрать посылку"], said)
    check("и на странице тоже", until(lambda: app.main.locator(".entry.is-done", has_text="Забрать посылку").count() == 1, 5))
    check("напоминание убрано", until(lambda: id_ not in toasts(), 8), list(toasts()))
    activate(clsid, f"undo|said|{app.today()}")
    check("«Вернуть» снимает отметку", until(lambda: app.line(id_)["state"] is None, 8), app.line(id_))
    activate(clsid, f"tomorrow|{id_}|{app.today()}")
    check("«Завтра» переносит", until(lambda: app.line(id_)["day"] == tomorrow, 8), app.line(id_))

    step("Без окна")
    app.main.locator(".titlebar button, .tb-btn").last.click()
    check("закрытое окно прячется, «Доска» работает", until(lambda: not visible("Доска"), 5) and running(), window("Доска"))
    told = until(lambda: toasts().get("tray"), 6)
    check("один раз сказано, где она теперь", told and "работает в фоне" in words(told)[0], told)
    shot("05-в-трее")
    activate(clsid, f"open||{tomorrow}")
    check("нажали на уведомление — окно вернулось", until(lambda: visible("Доска"), 6))
    day = str(int(tomorrow[-2:]))
    check("и открыта та страница", until(lambda: app.main.locator(".date .dn").first.inner_text() == day, 6), app.main.locator(".date").first.inner_text())
    app.call("reminders_set", change={"autostart": True})
    run = registry(r"Software\Microsoft\Windows\CurrentVersion\Run", next(iter_values(r"Software\Microsoft\Windows\CurrentVersion\Run")))
    check("запуск вместе с компьютером — без окна", "--hidden" in run, run)
    app.call("reminders_set", change={"autostart": False})

    step("PIN-код")
    app.call("pin_set", code="2580", current=None)
    at = soon()
    id2 = app.write(f"в {at} Секретное дело")
    rung = until(lambda: toasts().get(id2), 90, 1)
    check("в уведомлении нет текста дела", rung and words(rung) == [f"Напоминание на {at.lstrip('0')}", "Текст скрыт PIN-кодом"], rung)
    shot("06-pin")
    app.call("pin_off", current="2580")

    step("«Доска» закрыта совсем")
    id3 = app.write("Полить цветы")
    app.kill()
    check("не работает", not visible("Доска") and not running())
    check("нажали «Сделано» — Windows запустила её сама", activate(clsid, f"done|{id3}|{datetime.date.today().isoformat()}") and until(running, 10))
    time.sleep(5)
    check("без окна", not visible("Доска"), window("Доска"))
    as_user([app.exe], wait=20)
    check("второй запуск показывает окно", until(lambda: visible("Доска"), 8))
    shot("07-после")
    app.kill()
    app.start()
    check("дело отмечено", app.line(id3)["state"] == "done", app.line(id3))

    step("Claude")
    check("пока выключен — отказ словами", "включите его" in claude(app, "day_pages").get("error", ""), claude(app, "day_pages"))
    app.call("claude_set", on=True, write=True)
    r = claude(app, "add_line", text="в 21 позвонить бабушке #семья", subs=["Поздравить"])
    check("записал", r.get("line", {}).get("time") == "21:00", r)
    app.main.locator(".navitem", has_text="Сегодня").click()
    row = app.main.locator(".entry .t", has_text="позвонить бабушке")
    check("видно на странице, и есть «Вернуть»", until(lambda: row.count() == 1 and app.main.locator(".toast-btn").inner_text() == "Вернуть", 6), app.main.locator(".leaf").first.inner_text())
    shot("08-claude")
    app.main.locator(".toast-btn").click()
    check("«Вернуть» убирает", until(lambda: row.count() == 0, 6))
    app.kill()
    began = time.time()
    r = claude(app, "day_pages")
    check("«Доска» закрыта — запустилась сама и ответила", any(x["id"] == id3 for x in r.get("pages", [{}])[0].get("lines", [])), r)
    print(f"  ответ — через {time.time() - began:.1f} с")
    app.kill()
    uninstall(app)


def claude(app, tool, **args):
    """Как приложение Claude: запускает посредника и говорит с ним строками JSON через stdio."""
    ask = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "check", "version": "1"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": tool, "arguments": args}},
    ]
    relay, got = subprocess.Popen([app.exe, "--mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE), []
    # Вывод читается до конца, как у приложения Claude. Держит его кто-то ещё — ждать бесполезно.
    reader = threading.Thread(target=lambda: got.append(relay.communicate("\n".join(json.dumps(x) for x in ask).encode())[0]), daemon=True)
    reader.start()
    reader.join(60)
    if not got:
        return {"error": "посредник ответил, но его вывод не закрылся" if relay.poll() is not None else "посредник молчит"}
    result = json.loads(got[0].decode().splitlines()[-1])["result"]
    text = result["content"][0]["text"]
    return {"error": text} if result["isError"] else json.loads(text)


def iter_values(path):
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path) as k:
        for i in range(winreg.QueryInfoKey(k)[1]):
            name = winreg.EnumValue(k, i)[0]
            if re.search("doska|доска", name, re.I):
                yield name


def running():
    return bool(pids("doska.exe"))


def kill():
    subprocess.run(["taskkill", "/F", "/T", "/IM", "doska.exe"], capture_output=True)


def click(label):
    """Нажимает кнопку уведомления мышью, если Windows его показала."""
    import uiautomation as ui

    try:
        b = ui.GetRootControl().ButtonControl(searchDepth=12, Name=label)
        if not b.Exists(4, 0.5):
            return False
        r = b.BoundingRectangle
        user32.SetCursorPos((r.left + r.right) // 2, (r.top + r.bottom) // 2)
        time.sleep(0.2)
        user32.mouse_event(2, 0, 0, 0, 0)
        user32.mouse_event(4, 0, 0, 0, 0)
        time.sleep(1)
        return True
    except Exception as e:  # noqa: BLE001 — на сервере Windows уведомления могут не показываться вовсе
        print("  мышью не вышло:", e)
        return False


if __name__ == "__main__":
    if sys.argv[1] == "--нажать":
        press_toast(*sys.argv[2:4])
        sys.exit(0)
    try:
        main(sys.argv[1])
    finally:
        shot("конец")
        kill()
        if os.path.exists(LOG):
            with open(LOG, encoding="utf-8", errors="replace") as log:
                print("Журнал «Доски»:\n" + log.read()[-4000:])
        print(f"\n{passed} верно, {len(failed)} нет" + (": " + "; ".join(failed) if failed else ""))
    sys.exit(1 if failed else 0)
