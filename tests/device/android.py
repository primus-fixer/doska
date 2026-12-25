"""«Доска» на настоящем Android (эмулятор): напоминания, виджеты, быстрый ввод — в том числе когда она закрыта.

    python3 tests/device/android.py <doska.apk>

Нужны adb, запущенный эмулятор с правами root (образ без Google Play) и пакеты websocket-client и pillow. APK — для той же
архитектуры, собранный с `--features tauri/devtools`: проверка говорит с экраном «Доски» через отладку WebView. Номера в скобках
— строки таблицы «Трудные случаи» в docs/plan.md. Снимки экрана складываются в tests/device/shots.
"""

import datetime
import json
import os
import re
import subprocess
import sys
import time
import urllib.request
import xml.etree.ElementTree as ET

import websocket
from PIL import Image

APP = "io.github.primusfixer.doska"
HERE = os.path.dirname(os.path.abspath(__file__))
SHOTS = os.path.join(HERE, "shots")
passed, failed = 0, []


def check(name, good, info=""):
    global passed
    if good:
        passed += 1
        print(f"✓ {name}", flush=True)
    else:
        failed.append(name)
        print(f"✗ {name} → {info}", flush=True)
        shot(f"нет-{len(failed)}")


def step(name):
    print(f"\n— {name}", flush=True)


def adb(*args, timeout=90, binary=False):
    r = subprocess.run(["adb", *args], capture_output=True, timeout=timeout)
    return r.stdout if binary else r.stdout.decode("utf-8", "replace")


def sh(command, timeout=90):
    return adb("shell", command, timeout=timeout)


def until(f, secs=20, every=0.5):
    """Ждёт, пока `f` вернёт что-то кроме пустого."""
    end = time.time() + secs
    while True:
        try:
            got = f()
        except Exception as e:  # noqa: BLE001 — экран перерисовывается, страница перезагружается
            got, last = None, e
        if got or time.time() > end:
            return got
        time.sleep(every)


def shot(name):
    os.makedirs(SHOTS, exist_ok=True)
    raw = os.path.join(SHOTS, "raw.png")
    data = adb("exec-out", "screencap", "-p", binary=True)
    with open(raw, "wb") as f:
        f.write(data)
    try:
        Image.open(raw).convert("RGB").save(os.path.join(SHOTS, f"{name}.png"))
    except OSError as e:
        print(f"снимок {name} не получился: {e}")
    os.remove(raw)


# ---------- Экран телефона ----------


class Node:
    def __init__(self, e):
        self.text, self.desc, self.id, self.cls = e.get("text", ""), e.get("content-desc", ""), e.get("resource-id", ""), e.get("class", "")
        self.box = [int(x) for x in re.findall(r"-?\d+", e.get("bounds", "[0,0][0,0]"))]
        self.long = e.get("long-clickable") == "true"

    @property
    def middle(self):
        a, b, c, d = self.box
        return (a + c) // 2, (b + d) // 2

    def __repr__(self):
        return f"{self.text or self.desc or self.id}{self.box}"


def screen():
    sh("rm -f /sdcard/ui.xml; uiautomator dump /sdcard/ui.xml >/dev/null 2>&1")
    raw = sh("cat /sdcard/ui.xml")
    return [Node(e) for e in ET.fromstring(raw[raw.index("<?xml"):]).iter("node")] if "<?xml" in raw else []


def find(what, nodes=None):
    """Первое, у чего в тексте или описании есть `what` (или под что подходит функция)."""
    fits = what if callable(what) else lambda n: what.lower() in n.text.lower() or what.lower() in n.desc.lower()
    return next((n for n in nodes or screen() if fits(n)), None)


def tap(what, secs=15):
    n = until(lambda: find(what), secs)
    if n:
        sh("input tap {} {}".format(*n.middle))
        time.sleep(0.6)
    return n


def home():
    sh("input keyevent KEYCODE_HOME")
    time.sleep(1)


def shade(open_=True):
    sh("cmd statusbar expand-notifications" if open_ else "cmd statusbar collapse")
    time.sleep(1.2)


def notices():
    """Показанные уведомления «Доски»: метка → заголовок и текст."""
    out = {}
    for block in sh("dumpsys notification --noredact").split("NotificationRecord(")[1:]:
        if f"pkg={APP}" not in block:
            continue
        tag = re.search(r"tag=(\S+)", block)
        title = re.search(r"android\.title=String \((.*)\)", block)
        text = re.search(r"android\.text=String \((.*)\)", block)
        out[tag.group(1) if tag else "?"] = (title.group(1) if title else "", text.group(1) if text else "")
    return out


def alarms():
    """Будильники «Доски», которые будят телефон: моменты Unix."""
    out = []
    for block in re.split(r"\n\s+(?=RTC)", sh("dumpsys alarm")):
        if APP not in block.split("\n")[0] or not block.startswith("RTC_WAKEUP"):
            continue
        when = re.search(r"origWhen=(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d)", block)
        if when:
            out.append(when.group(1))
    return sorted(set(out))


def now():
    return sh("date +'%Y-%m-%d %H:%M:%S'").strip()


def set_time(text):
    """Часы телефона по его поясу: «2026-12-25 15:59:30»."""
    unix = int(sh(f"date -d '{text}' +%s").strip())
    print(f"  часы: {text} ({sh(f'cmd alarm set-time {unix * 1000}').strip() or 'поставлены'})", flush=True)
    time.sleep(1.5)


# ---------- Экран «Доски» изнутри ----------


class Page:
    def __init__(self):
        self.ws = None

    def connect(self):
        pid = until(lambda: sh(f"pidof {APP}").strip().split(" ")[0], 30)
        adb("forward", "--remove-all")
        adb("forward", "tcp:9222", f"localabstract:webview_devtools_remote_{pid}")

        def target():
            pages = json.loads(urllib.request.urlopen("http://127.0.0.1:9222/json", timeout=5).read())
            return next((p["webSocketDebuggerUrl"] for p in pages if p.get("type") == "page"), None)

        url = until(target, 30)
        if not url:
            raise RuntimeError("экран «Доски» не отвечает")
        self.ws = websocket.create_connection(url, timeout=40, suppress_origin=True)
        self.n = 0
        until(lambda: self.js("!!window.__TAURI_INTERNALS__ && !!document.querySelector('.app')"), 30)

    def js(self, code):
        self.n += 1
        self.ws.send(json.dumps({"id": self.n, "method": "Runtime.evaluate", "params": {"expression": code, "awaitPromise": True, "returnByValue": True}}))
        while True:
            m = json.loads(self.ws.recv())
            if m.get("id") == self.n:
                break
        r = m.get("result", {})
        if "exceptionDetails" in r:
            raise RuntimeError(json.dumps(r["exceptionDetails"].get("exception", r["exceptionDetails"]), ensure_ascii=False)[:400])
        return r.get("result", {}).get("value")

    def call(self, command, **args):
        return self.js(f"window.__TAURI_INTERNALS__.invoke({json.dumps(command)}, {json.dumps(args, ensure_ascii=False)})")

    def write(self, text, day=None, pen="own", guess=False):
        """Дописанная строка — как с клавиатуры; возвращает номер."""
        day = day or self.today()
        id_ = os.urandom(8).hex()
        how = {"was": None, "skip": [], "pen": pen, "guess": guess, "typing": False}
        done = self.call("line_write", line={"id": id_, "text": text, "new": {"id": id_, "day": day, "ink": pen}, "next": False, "how": how}, session=None)
        return done["line"] or id_

    def today(self):
        return self.call("now", zone=None)["day"]

    def lines(self, day=None):
        p = self.call("pages", days=[day or self.today()])[0]
        return [x for x in p["spans"] + p["top"] + p["rest"] if not x["moved"]]

    def line(self, id_):
        return self.call("line", id=id_)


def launch(page, extra=""):
    sh(f"am start -W -n {APP}/.MainActivity {extra}")
    page.connect()


def add(day, n):
    return (datetime.date.fromisoformat(day) + datetime.timedelta(days=n)).isoformat()


WIDGETS = ["day", "line", "date", "next", "week"]


def main(apk):
    page = Page()
    adb("root")
    time.sleep(2)
    adb("wait-for-device")
    for s in ["settings put global auto_time 0", "settings put global auto_time_zone 0", "settings put global window_animation_scale 0", "settings put global transition_animation_scale 0", "settings put global animator_duration_scale 0", "settings put system screen_off_timeout 1800000", "svc power stayon true", "input keyevent KEYCODE_WAKEUP", "wm dismiss-keyguard", "settings put system time_12_24 24"]:
        sh(s)
    sh("cmd alarm set-timezone Europe/Moscow")
    set_time("2026-12-25 12:40:00")
    print("Android", sh("getprop ro.build.version.release").strip(), sh("wm size").strip(), sh("wm density").strip(), now())

    step("Установка и первый запуск")
    print(adb("install", "-r", "-g" if False else "-r", apk, timeout=300).strip())
    adb("logcat", "-c")
    launch(page)
    check("«Доска» открылась", page.today() == "2026-12-25", page.today())
    for text, pen in [("Купить ёлку", "own"), ("Согласовать спецификацию", "work"), ("в 11 Созвон с монтажниками", "work"), ("Ответить проектировщикам про кабель и шкафы", "work"), ("Позвонить в автосервис", "own")]:
        page.write(text, pen=pen)
    page.write("завтра в 15 каток на 2 часа")
    page.write("командировка с 28 по 30 декабря событие", pen="work")
    parcel = page.write("в 16 Забрать посылку")
    page.call("line_change", id=parcel, patch={"note": "Пункт выдачи на углу"}, next=False, session=None)
    done = next(x["id"] for x in page.lines() if x["text"].startswith("Согласовать"))
    page.call("line_mark", id=done, mark="done", session=None)
    page.js("location.reload()")
    time.sleep(3)
    page.connect()
    shot("01-доска")

    step("Разрешения")
    r = page.call("reminders")
    print(" ", json.dumps(r, ensure_ascii=False))
    check("точное время разрешено при установке", r["phone"]["exact"])
    page.js("void window.__TAURI_INTERNALS__.invoke('phone', { what: 'allow' })")
    time.sleep(1.5)
    shot("02-разрешение")
    check("телефон спросил про уведомления", tap(lambda n: n.id.endswith("permission_allow_button"), 10))
    check("уведомления разрешены", until(lambda: page.call("reminders")["phone"]["allowed"], 10))

    step("Виджеты")
    check("главный экран ставит виджеты сам", r["phone"]["pins"])
    for name in WIDGETS:
        page.js(f"void window.__TAURI_INTERNALS__.invoke('phone', {{ what: 'pin', name: '{name}' }})")
        time.sleep(1.5)
        if name == "day":
            shot("03-поставить")
        if not tap(lambda n: re.search(r"add (to home screen|automatically)|добавить", n.text, re.I) and "button" in n.cls.lower(), 12):
            print("  ", [n for n in screen() if n.text or n.desc][:20])
        time.sleep(1)
        sh(f"am start -n {APP}/.MainActivity >/dev/null")
        time.sleep(1)
    placed = until(lambda: (w := page.call("reminders")["phone"]["widgets"]) and len(w) == 5 and w, 10)
    check("стоят все пять", placed, page.call("reminders")["phone"]["widgets"])
    home()
    pages(3, "04-виджеты")
    print("  процессы:", sh(f"ps -A -o PID,RSS,NAME | grep {APP}").strip().replace("\n", " | "))
    print("\n".join(log("KitBg|AndroidRuntime|doska")[-40:]))
    return page


def pages(count, name):
    """Снимки страниц главного экрана слева направо; остаётся на первой."""
    w, h = map(int, re.findall(r"(\d+)x(\d+)", sh("wm size"))[-1])
    for i in range(count):
        time.sleep(0.8)
        shot(f"{name}-{i + 1}")
        sh(f"input swipe {w - 80} {h // 2} 80 {h // 2} 250")
    home()
    home()


def log(pattern):
    return [x for x in adb("logcat", "-d", "-v", "brief").split("\n") if re.search(pattern, x)]


def result():
    print(f"\n{passed} верно, {len(failed)} нет" + (": " + "; ".join(failed) if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    try:
        main(sys.argv[1])
    finally:
        shot("конец")
        print("\n".join(log("AndroidRuntime|KitBg|FATAL")[-60:]))
    sys.exit(result())
