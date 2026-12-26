"""«Доска» на настоящем Android (эмулятор): напоминания, виджеты, быстрый ввод, фото, печать и итоги — в том числе когда она
закрыта.

    python3 tests/device/android.py <doska.apk> [шаги]

Шаги — названия функций ниже, когда нужны не все: `photos paper`.

Нужны adb, запущенный эмулятор с правами root (образ без Google Play) и пакеты websocket-client, pillow, pillow-heif и pymupdf. APK — для той же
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
from PIL import Image, ImageDraw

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
        except Exception:  # noqa: BLE001 — экран перерисовывается, страница перезагружается
            got = None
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
        # «25 декабря» — с неразрывным пробелом: искать удобнее с обычным.
        self.text, self.desc = (e.get(k, "").replace("\xa0", " ") for k in ("text", "content-desc"))
        self.id, self.cls = e.get("resource-id", ""), e.get("class", "")
        self.box = [int(x) for x in re.findall(r"-?\d+", e.get("bounds", "[0,0][0,0]"))]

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
    """Первая страница главного экрана: первое нажатие открывает его, второе — возвращает на неё."""
    for _ in range(2):
        sh("input keyevent KEYCODE_HOME")
        time.sleep(1.2)


def shade(open_=True):
    sh("cmd statusbar expand-notifications" if open_ else "cmd statusbar collapse")
    time.sleep(1.2)


def unfold(what):
    """Раскрывает уведомление с такими словами: кнопки сразу видны только у самого верхнего."""
    nodes = screen()
    n = find(what, nodes)
    arrows = [x for x in nodes if x.id.endswith("expand_button")]
    if n and arrows:
        near = min(arrows, key=lambda x: abs(x.middle[1] - n.middle[1]))
        if "expand" in near.desc.lower() or "разверн" in near.desc.lower():
            sh("input tap {} {}".format(*near.middle))
            time.sleep(0.7)


def notices():
    """Показанные уведомления «Доски»: метка → заголовок и текст."""
    out = {}
    for block in sh("dumpsys notification --noredact").split("NotificationRecord(")[1:]:
        if f"pkg={APP}" not in block:
            continue
        tag = re.search(r"tag=(\S+)", block)
        title = re.search(r"android\.title=String \((.*)\)", block)
        # В тексте бывает несколько строк.
        text = re.search(r"android\.text=String \((.*?)\)\s*\n", block, re.S)
        out[tag.group(1) if tag else "?"] = tuple(x.group(1).replace("\xa0", " ") if x else "" for x in (title, text))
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


def processes():
    """Окно «Доски» и процессы, в которых WebView держит экраны."""
    return sh(f"pidof {APP}").split() + sh("ps -A -o PID,NAME | grep sandboxed_process").split()[::2]


def awake():
    """Спрятанное приложение Android замораживает — и окно, и отдельно процесс с его экраном, — а проверка спрашивает экран и
    тогда. Процесс «:day» — как у всех."""
    for pid in processes():
        sh(f"am unfreeze --sticky {pid}")


class Page:
    def __init__(self):
        self.ws = None

    def connect(self):
        pid = self.pid = until(lambda: sh(f"pidof {APP}").strip().split(" ")[0], 30)
        adb("forward", "--remove-all")
        adb("forward", "tcp:9222", f"localabstract:webview_devtools_remote_{pid}")

        def target():
            pages = json.loads(urllib.request.urlopen("http://127.0.0.1:9222/json", timeout=5).read())
            return next((p["webSocketDebuggerUrl"] for p in pages if p.get("type") == "page"), None)

        url = until(target, 30)
        if not url:
            raise RuntimeError("экран «Доски» не отвечает")
        self.ws = websocket.create_connection(url, timeout=15, suppress_origin=True)
        self.n = 0
        until(lambda: self.ask("!!window.__TAURI_INTERNALS__ && !!document.querySelector('.app')"), 30)
        # Процесс экрана появляется вместе с ним.
        awake()

    def js(self, code):
        for go in range(3):
            try:
                return self.ask(code)
            except websocket.WebSocketTimeoutException:
                # Не заморожена, а молчит — значит, зависла: видно, на чём стоят её потоки.
                state = {p: sh(f"cat /sys/fs/cgroup/uid_*/pid_{p}/cgroup.freeze /sys/fs/cgroup/apps/uid_*/pid_{p}/cgroup.freeze 2>/dev/null").strip() for p in processes()}
                print("  «Доска» не ответила; заморожено (1 — да):", state, flush=True)
                if go:
                    print(sh(f"debuggerd -b {self.pid}")[:12000], flush=True)
                awake()
                self.connect()
        return self.ask(code)

    def ask(self, code):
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

    def add(self, day, text, **more):
        """Строка целиком, без разбора; возвращает номер."""
        id_ = os.urandom(8).hex()
        self.call("line_add", line={"id": id_, "day": day, "text": text, **more}, session=None)
        return id_

    def habit(self, text, often=None, id_=None, **more):
        """Новая привычка — или поправленная, если дать её номер; возвращает номер."""
        id_ = id_ or os.urandom(8).hex()
        self.call("habit_save", id=id_, habit={"text": text, "often": often or {"days": [1, 2, 3, 4, 5, 6, 7]}, **more}, session=None)
        return id_

    def amount(self, id_, day=None):
        """Сколько сделано за день: у простой привычки — 0 или 1."""
        day = day or self.today()
        h = next(x for x in self.call("habits", **{"from": day, "to": day}) if x["id"] == id_)
        return next((c["n"] for c in h["counts"] if c["day"] == day), int(day in h["done"]))

    def today(self):
        return self.call("now", zone=None)["day"]

    def lines(self, day=None):
        p = self.call("pages", days=[day or self.today()])[0]
        return [x for x in p["spans"] + p["top"] + p["rest"] if not x["moved"]]

    def line(self, id_):
        return self.call("line", id=id_)


def touch(page, css, has=""):
    """Касание по настоящему месту на экране: страница занимает его целиком."""
    code = f"(() => {{ const e = [...document.querySelectorAll({json.dumps(css)})].find(x => x.textContent.includes({json.dumps(has)})); if (!e) return null; e.scrollIntoView({{ block: 'nearest' }}); const r = e.getBoundingClientRect(); return [(r.x + r.width / 2) * devicePixelRatio, (r.y + r.height / 2) * devicePixelRatio] }})()"
    at = until(lambda: page.js(code), 8)
    if at:
        sh("input tap {:.0f} {:.0f}".format(*at))
        time.sleep(0.8)
    return at


def launch(page):
    sh(f"am start -W -n {APP}/.MainActivity")
    awake()
    page.connect()


def add(day, n):
    return (datetime.date.fromisoformat(day) + datetime.timedelta(days=n)).isoformat()


WIDGETS = ["day", "line", "date", "next", "week", "habits"]


def main(apk, only=()):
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
    print("  ", sh("dumpsys webviewupdate | grep -m1 'Current WebView package'").strip())
    room = page.js("(() => { const d = document.createElement('div'); d.style.cssText = 'position:fixed;height:env(safe-area-inset-top)'; document.body.append(d); const h = d.offsetHeight; d.remove(); return h })()")
    check("страница не заходит под строку состояния", room >= 20, room)
    for text, pen in [("Купить ёлку", "own"), ("Согласовать спецификацию", "work"), ("в 11 Созвон с монтажниками", "work"), ("Ответить проектировщикам про кабель и шкафы", "work"), ("Позвонить в автосервис", "own")]:
        page.write(text, pen=pen)
    page.write("завтра в 15 каток на 2 часа")
    page.write("командировка с 28 по 30 декабря событие", pen="work")
    parcel = page.write("в 16 Забрать посылку")
    page.call("line_change", id=parcel, patch={"note": "Пункт выдачи на углу"}, next=False, session=None)
    done = next(x["id"] for x in page.lines() if x["text"].startswith("Согласовать"))
    page.call("line_mark", id=done, mark="done", session=None)
    water = page.habit("Вода", goal={"n": 8, "unit": "стаканов", "step": 1})
    charge = page.habit("Зарядка")
    page.habit("Читать", goal={"n": 20, "unit": "страниц", "step": 5}, ink="work")
    run = page.habit("Бег", {"times": 4})
    for n in range(1, 7):
        page.call("habit_mark", id=charge, day=add(page.today(), -n), amount={"n": 1}, session=None)
    for n in (2, 4):
        page.call("habit_mark", id=run, day=add(page.today(), -n), amount={"n": 1}, session=None)
    page.call("habit_mark", id=water, day=page.today(), amount={"n": 3}, session=None)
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

    steps = {
        "widgets": lambda: widgets(page, r),
        "previews": lambda: previews(page, water, charge),
        "icon": lambda: icon(page),
        "opens": lambda: opens(page),
        "marks": lambda: marks(page),
        "habits": lambda: habits(page, water, charge),
        "reminders": lambda: reminders(page, parcel),
        "share": lambda: share(page),
        "photos": lambda: photos(page),
        "paper": lambda: paper(page),
        "details": lambda: details(page),
        "clocks": lambda: clocks(page),
        "looks": lambda: looks(page),
        "pin": lambda: pin(page),
        "reboot": lambda: reboot(page),
        "update": lambda: update(page, apk),
        "resize": resize,
        "totals": lambda: totals(page),
    }
    for name, go in steps.items():
        if not only or name in only:
            go()


def widgets(page, r):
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
    placed = until(lambda: (w := page.call("reminders")["phone"]["widgets"]) and len(w) == len(WIDGETS) and w, 10)
    check("стоят все шесть", placed, page.call("reminders")["phone"]["widgets"])
    home()
    pages(4, "04-виджеты")
    print("  процессы:", sh(f"ps -A -o PID,RSS,NAME | grep {APP}").strip().replace("\n", " | "))


def frame(n):
    """Границы виджета, в котором стоит `n`: у корня его разметки номер android:id/background."""
    over = [h for h in screen() if h.box[0] <= n.middle[0] <= h.box[2] and h.box[1] <= n.middle[1] <= h.box[3]]
    root = next((h for h in over if h.id == "android:id/background"), None)
    if not root:
        print("  вокруг:", [(h.cls, h.id, h.box) for h in over])
    return root and root.box


def previews(page, water, charge):
    """Картинки для списка виджетов (res/drawable-nodpi/doska_preview_*): вид поменялся — взять отсюда новые."""
    # И привычки — в разгаре дня: что-то отмечено, что-то наполовину.
    page.call("habit_mark", id=charge, day=page.today(), amount={"n": 1}, session=None)
    page.call("habit_mark", id=water, day=page.today(), amount={"n": 5}, session=None)
    # Неделя на картинке — обычная, а не с одним сегодняшним днём.
    extra = [page.add("2026-12-22", "Выставка", kind="event", ink="work", until="2026-12-24")]
    for day, inks in {21: "work own own", 22: "work own", 23: "work work own", 24: "own work", 26: "own own", 27: "own"}.items():
        for ink in inks.split():
            extra.append(page.add(f"2026-12-{day}", "дело", ink=ink))
            if day < 25:
                page.call("line_mark", id=extra[-1], mark="done", session=None)
    marks = {"day": "Отметить: Купить ёлку", "line": "Писать: рабочее", "date": "25 декабря, пятница, осталось", "next": "Дальше: 16:00", "week": "27 декабря, ", "habits": "Зарядка, "}
    unit = int(re.findall(r"\d+", sh("wm density"))[-1]) / 160
    for name, what in marks.items():
        n = seek(what)
        box = frame(n) if n else None
        if not box:
            print("  нет рамки виджета", name, n)
            continue
        shot("рамка")
        whole = Image.open(os.path.join(SHOTS, "рамка.png")).convert("RGBA").crop(box)
        # Углы скругляет главный экран: под ними видны обои, а в картинке их быть не должно.
        mask = Image.new("L", [x * 4 for x in whole.size], 0)
        ImageDraw.Draw(mask).rounded_rectangle([0, 0, mask.width - 1, mask.height - 1], 28 * unit * 4, fill=255)
        whole.putalpha(mask.resize(whole.size, Image.LANCZOS))
        whole.save(os.path.join(SHOTS, f"превью-{name}.png"))
        os.remove(os.path.join(SHOTS, "рамка.png"))
        print("  превью", name, whole.size)
    for id_ in extra:
        page.call("line_remove", id=id_, next=False)
    page.call("habit_mark", id=charge, day=page.today(), amount={"n": 0}, session=None)
    page.call("habit_mark", id=water, day=page.today(), amount={"n": 3}, session=None)


def icon(page):
    step("Действия значка")
    known = sh(f"cmd shortcut get-shortcuts --user 0 {APP}")
    check("«Новое дело», «Неделя» и «Наборы»", all(x in known for x in ("Новое дело", "Неделя", "Наборы")), known[:600])
    sh(f"am start -a {APP}.OPEN -d doska://open/week/ --es what week --es day '' -n {APP}/.MainActivity")
    check("«Неделя» открывает неделю", until(lambda: page.js("!!document.querySelector('.bottomnav button.on')?.textContent.includes('Неделя')"), 8))
    sh(f"am start -a {APP}.OPEN -d doska://open//2026-12-26 --es what '' --es day 2026-12-26 -n {APP}/.MainActivity")
    check("день из виджета «Неделя» открывает его страницу", until(lambda: page.js("document.querySelector('.date .dn')?.textContent") == "26", 8), page.js("document.querySelector('.date')?.textContent"))
    page.js("[...document.querySelectorAll('.bottomnav button')][0].click()")
    home()


def opens(page):
    step("Нажатие, которое само запускает «Доску»")

    def close(swiped=False):
        """Процесса нет; `swiped` — и окна тоже: «Доску» смахнули из недавних."""
        home()
        if swiped:
            task = re.search(rf"taskId=(\d+)[^\n]*{APP}", sh("am stack list"))
            sh(f"am stack remove {task.group(1)}" if task else "true")
            time.sleep(1)
        sh(f"am kill {APP}")
        if not until(lambda: not sh(f"pidof {APP}").strip(), 10):
            print("  «Доска» не закрылась", sh(f"pidof {APP}").strip(), sh("am stack list")[:600])

    def go(what):
        sh(f"am start -a {APP}.OPEN -d doska://open/{what}/ --es what {what} --es day '' -n {APP}/.MainActivity")
        page.connect()

    where = lambda: page.js("document.querySelector('.bottomnav button.on')?.textContent + (document.querySelector('.hrow') ? ', привычки' : '')")  # noqa: E731
    for swiped, name in [(False, "Android закрыл процесс"), (True, "смахнули из недавних")]:
        close(swiped)
        go("habits")
        check(f"{name}: «Привычки» из виджета", until(lambda: where() == "Месяц, привычки", 10), where())
        close()
        sh(f"monkey -p {APP} -c android.intent.category.LAUNCHER 1")
        page.connect()
        time.sleep(2)
        check(f"{name}: потом открыли значком — «Сегодня», а не прошлое нажатие", where() == "Сегодня", where())
    home()


def marks(page):
    step("Отметка в виджете (16)")
    tree = next(x["id"] for x in page.lines() if x["text"] == "Купить ёлку")
    check("в виджете «День» есть дело", seek("Отметить: Купить ёлку"))
    tap("Отметить: Купить ёлку", 5)
    check("нажали на кружок — отмечено", until(lambda: page.line(tree)["state"] == "done", 10), page.line(tree))
    check("и виджет перерисован", until(lambda: find("Снять отметку: Купить ёлку"), 10))
    check("открытая «Доска» узнала сама", until(lambda: page.js("[...document.querySelectorAll('.entry.is-done .t')].some(e => e.textContent === 'Купить ёлку')"), 10))
    shot("05-отмечено")
    tap("Снять отметку: Купить ёлку", 5)
    check("нажали ещё раз — снято", until(lambda: page.line(tree)["state"] is None, 10), page.line(tree))
    tap("25 декабря, пятница", 5)
    check("нажали на дату — открылась «Доска»", until(lambda: APP in front(), 10), front())
    home()


def habits(page, water, charge):
    step("Привычки: виджет, страница, напоминание")
    check("в виджете — сегодняшние", seek("Вода, 3 из 8 стаканов"), [n.desc for n in screen() if n.desc][:30])
    shot("05-привычки")
    tap("Зарядка, не отмечено", 5)
    check("нажали — отмечена", until(lambda: page.amount(charge) == 1, 10))
    n = until(lambda: find("Зарядка, сделано"), 10)
    check("виджет перерисован, серия — вместе с сегодняшним днём", n and "7 дней подряд" in n.desc, n)
    tap("Вода, 3 из 8", 5)
    check("где считают — прибавился стакан", until(lambda: page.amount(water) == 4, 10) and until(lambda: find("Вода, 4 из 8 стаканов"), 10), page.amount(water))
    check("открытая «Доска» узнала сама", until(lambda: "4/8" in page.js("document.querySelector('.habits')?.textContent ?? ''"), 10), page.js("document.querySelector('.habits')?.textContent"))
    shot("05-привычки-отмечены")
    # Мимо клеток — пустое место справа внизу.
    box = frame(find("Вода, "))
    if box:
        sh("input tap {} {}".format(box[2] - 24, box[3] - 24))
    check("мимо клеток — сетка месяца", until(lambda: APP in front() and page.js("!!document.querySelector('.hrow')"), 10), (box, front()))
    time.sleep(1)
    shot("05-сетка")
    page.js("[...document.querySelectorAll('.bottomnav button')][0].click()")
    time.sleep(1)
    at = page.js("(() => { const e = [...document.querySelectorAll('.habit')].find(x => x.textContent.startsWith('Вода')); e.scrollIntoView({ inline: 'nearest', block: 'nearest' }); const r = e.getBoundingClientRect(); return [(r.x + r.width / 2) * devicePixelRatio, (r.y + r.height / 2) * devicePixelRatio] })()")
    sh("input swipe {0:.0f} {1:.0f} {0:.0f} {1:.0f} 900".format(*at))
    check("долгое нажатие — точное число", until(lambda: page.js("document.querySelector('.sheet .counter-n input')?.value") == "4", 6), page.js("document.querySelector('.sheet')?.textContent"))
    check("и оно не прибавило стакан и не выделило слово", page.amount(water) == 4 and page.js("String(getSelection())") == "", (page.amount(water), page.js("String(getSelection())")))
    shot("05-число")
    sh("input keyevent KEYCODE_BACK")
    until(lambda: page.js("!document.querySelector('.sheet')"), 4)
    home()
    page.habit("Вода", id_=water, goal={"n": 8, "unit": "стаканов", "step": 1}, remind="13:20")
    until(lambda: any(a[11:16] == "13:20" for a in alarms()), 8)
    sh(f"am kill {APP}")
    set_time("2026-12-25 13:19:50")
    got = until(lambda: notices().get(f"habit:{water}"), 40)
    check("в свой час — напоминание, сколько уже сделано", got == ("Вода", "4 из 8 стаканов"), got)
    launch_quietly(page)
    shade()
    shot("06-привычка")
    check("кнопка «+1» есть", tap(lambda n: n.text == "+1", 8))
    check("прибавилось без открытия «Доски»", until(lambda: page.amount(water) == 5, 10), page.amount(water))
    said = until(lambda: notices().get("said"), 6)
    check("сказано, сколько стало", said and "5 из 8" in " ".join(said), said)
    unfold("5 из 8")
    tap("Вернуть", 6)
    check("«Вернуть» отнимает", until(lambda: page.amount(water) == 4, 10), page.amount(water))
    check("и напоминание снова на месте", until(lambda: f"habit:{water}" in notices(), 6), notices())
    unfold("4 из 8 стаканов")
    tap(lambda n: n.text == "Всё", 6)
    check("«Всё» — вся норма", until(lambda: page.amount(water) == 8, 10), page.amount(water))
    shade(False)
    page.habit("Вода", id_=water, goal={"n": 8, "unit": "стаканов", "step": 1})


def reminders(page, parcel):
    step("Напоминание")
    check("будильники стоят: 16:00 и завтра 15:00", until(lambda: [a[5:16] for a in alarms()] == ["12-25 16:00", "12-26 15:00"], 5), alarms())
    sh(f"am kill {APP}")
    sh("dumpsys battery unplug; dumpsys deviceidle force-idle")
    set_time("2026-12-25 15:59:45")
    got = until(lambda: notices().get(parcel), 60)
    print("  пришло:", now(), got)
    check("пришло в срок, пока телефон спит, а «Доска» закрыта", got == ("Забрать посылку", "Сегодня в 16:00. Пункт выдачи на углу") and now() < "2026-12-25 16:00:20", (got, now()))
    sh("dumpsys deviceidle unforce; dumpsys battery reset")
    shade()
    shot("06-напоминание")
    launch_quietly(page)
    shade()
    check("кнопка «Сделано» есть", tap("Сделано", 8))
    check("«Сделано» — без открытия «Доски»", until(lambda: page.line(parcel)["state"] == "done", 10), page.line(parcel))
    time.sleep(1)
    shot("07-сделано")
    n = notices()
    check("вместо него — ответ с «Вернуть»", parcel not in n and n.get("said", ("",))[0] == "Сделано", n)
    unfold("Забрать посылку")
    tap("Вернуть", 6)
    check("«Вернуть» снимает отметку", until(lambda: page.line(parcel)["state"] is None, 10))
    check("и возвращает напоминание", until(lambda: parcel in notices(), 6), notices())
    unfold("Забрать посылку")
    tap("Через час", 6)
    check("«Через час» — новый будильник", until(lambda: any(a[11:16] in ("17:00", "17:01") for a in alarms()), 8), alarms())
    print("  ответ:", notices().get("said"))
    shade(False)
    page.call("reminders_set", change={"prefs": {"on": True, "morning": "08:00", "evening": "21:00", "open": False}})
    time.sleep(1.5)
    set_time("2026-12-25 20:59:50")
    got = until(lambda: notices().get("evening"), 40)
    check("вечером — что осталось", got and got[0].startswith("Осталось"), got)
    shade()
    shot("08-вечер")
    shade(False)


def share(page):
    step("«Поделиться» и быстрый ввод")
    send = lambda extra: sh(f"am start -a android.intent.action.SEND -t text/plain {extra} -n {APP}/io.github.primusfixer.doska.day.QuickActivity")  # noqa: E731
    send("--es android.intent.extra.SUBJECT 'Как утеплить окна' --es android.intent.extra.TEXT 'https://example.com/okna'")
    time.sleep(3)
    shot("09-поделиться")
    check("окошко открылось с названием", find("Как утеплить окна"), screen())
    tap("Записать", 6)
    line = until(lambda: next((x for x in page.lines() if x["text"] == "Как утеплить окна"), None), 10)
    check("дело записано, ссылка — в заметке", line and line["note"] == "https://example.com/okna", line)
    home()
    check("в виджете есть строка «Новое дело»", seek("Писать: рабочее"))
    tap("Писать: рабочее", 6)
    time.sleep(2.5)
    shot("10-быстрый-ввод")
    send("--es android.intent.extra.TEXT 'послезавтра в 15 созвон #объект'")
    time.sleep(2.5)
    shot("11-понято")
    check("понятое видно", find("15:00") and find("#объект"), screen())
    tap("Записать", 6)
    day = add(page.today(), 2)
    check("дело ушло на послезавтра, метка — в поле", until(lambda: any((x["text"], x["time"], x["tags"]) == ("созвон", "15:00", ["объект"]) for x in page.lines(day)), 10), page.lines(day))
    home()


def samples():
    """Снимки как с телефона: JPEG лежит на боку, а в нём сказано, как его повернуть; второй — HEIC."""
    import pillow_heif

    pillow_heif.register_heif_opener()
    out = []
    for name, size, colour in (("shkaf.jpg", (4000, 3000), "#7A8F6A"), ("shchit.heic", (3000, 2000), "#8A6F5A")):
        im = Image.new("RGB", size, colour)
        d = ImageDraw.Draw(im)
        for x in range(0, size[0], 200):
            d.line([(x, 0), (size[0] - x, size[1])], fill="#EEE7D8", width=9)
        path = os.path.join(HERE, name)
        turn = Image.Exif()
        turn[0x0112] = 6
        im.save(path, **({"exif": turn, "quality": 92} if name.endswith("jpg") else {"quality": 80}))
        adb("push", path, f"/sdcard/Pictures/{name}")
        os.remove(path)
        out.append(name)
    sh("content call --uri content://media --method scan_volume --arg external_primary")
    rows = sh("content query --uri content://media/external/images/media --projection _id:_display_name")
    return {name: re.search(rf"_id=(\d+), _display_name={re.escape(name)}", rows).group(1) for name in out if re.search(rf"_id=(\d+), _display_name={re.escape(name)}", rows)}


def photos(page):
    step("Фото: «Поделиться», галерея, HEIC, камера")
    ids = samples()
    check("снимки — в галерее телефона", len(ids) == 2, ids)

    def send(name, extra=""):
        # От имени оболочки: разрешение прочитать снимок передаётся вместе с ним, как из галереи.
        uri = f"content://media/external/images/media/{ids[name]}"
        kind = "image/heic" if name.endswith("heic") else "image/jpeg"
        out = sh(f"su shell am start -a android.intent.action.SEND -d {uri} -t {kind} --eu android.intent.extra.STREAM {uri} {extra} --grant-read-uri-permission -n {APP}/io.github.primusfixer.doska.day.QuickActivity 2>&1")
        time.sleep(3.5)
        return out

    shots = lambda day, text: next((x["photos"] for x in page.lines(day) if x["text"] == text), None)  # noqa: E731
    out = send("shkaf.jpg", "--es android.intent.extra.TEXT 'завтра сверить шкаф'")
    check("снимок виден в окошке", find("Убрать фото"), (out[-300:], log("KitBg")[-5:]))
    shot("11-поделиться-снимком")
    tap("Записать", 6)
    day = add(page.today(), 1)
    got = until(lambda: shots(day, "сверить шкаф"), 15)
    check("дело на завтра, снимок уменьшен и повёрнут", got and [(p["w"], p["h"]) for p in got] == [(1200, 1600)], got)
    send("shchit.heic")
    tap("Записать", 6)
    got = until(lambda: shots(None, "Фото"), 15)
    check("без слов — заметка «Фото»; HEIC стал JPEG", got and [(p["w"], p["h"]) for p in got] == [(1600, 1067)] and page.call("blob_url", id=got[0]["photo"]).startswith("data:image/jpeg"), got)
    launch(page)
    page.js("location.reload()")
    time.sleep(3)
    page.connect()
    shot("11-фото-на-странице")

    # Карточка первой строки, у которой есть заметка или подпункты.
    id_ = page.js("document.querySelector('.entry:has(.extras)')?.dataset.id")
    at = lambda: len(page.line(id_)["photos"])  # noqa: E731
    was = at()
    touch(page, ".entry .extras")
    # Что сказала «Доска» — на случай, если снимков в карточке не окажется.
    page.js("window.__seen = []; addEventListener('unhandledrejection', (e) => __seen.push(String(e.reason))); new MutationObserver(() => { const t = document.querySelector('.toast')?.textContent; if (t && __seen.at(-1) !== t) __seen.push(t); }).observe(document.body, { childList: true, subtree: true, characterData: true })")
    for go in (1, 2):
        touch(page, ".sheet .iconchip", "Из галереи")
        pick = until(lambda: [n for n in screen() if re.search(r"photo taken|снято|^shkaf|^shchit", n.desc + " " + n.text, re.I)], 12)
        if go == 1:
            shot("11-галерея")
            check("открылась галерея телефона", pick, (front(), [n for n in screen() if n.text or n.desc][:20]))
        for n in (pick or [])[:2]:
            sh("input tap {} {}".format(*n.middle))
            time.sleep(0.8)
        tap(lambda n: re.search(r"^(add|done|select|open|добавить|готово|выбрать|открыть)\b", n.text.strip(), re.I), 6)
        good = until(lambda: at() == was + 2 * go, 25)
        check(f"оба снимка в карточке, и HEIC тоже — раз {go}", good, (was, at(), page.js("__seen"), front(), log("KitMedia")[-5:]))
    sizes = sorted({(p["w"], p["h"]) for p in page.line(id_)["photos"]})
    check("уменьшены, а лежавший на боку — повёрнут", sizes == [(1200, 1600), (1600, 1067)], sizes)
    time.sleep(1)
    shot("11-карточка-фото")

    touch(page, ".sheet .iconchip", "Снять")
    # Камера нужна и для QR-кода при подключении устройства, поэтому один раз телефон спросит.
    if until(lambda: "permission" in front().lower(), 5):
        shot("11-камера-можно")
        tap(lambda n: n.id.endswith("permission_allow_foreground_only_button"), 5)
    seen = until(lambda: re.search("camera", front(), re.I), 10)
    check("«Снять» открывает камеру", seen, front())
    if seen:
        time.sleep(3)
        for what in (r"^(next|ok|got it|далее|while using the app|only this time|allow)$",) * 3:
            tap(lambda n, w=what: re.search(w, n.text.strip(), re.I) and "button" in n.cls.lower(), 2)
        shot("11-камера")
        tap(lambda n: re.search(r"shutter|take photo|снять|затвор", n.desc, re.I), 6)
        time.sleep(3)
        shot("11-камера-снято")
        tap(lambda n: re.search(r"^(done|ok|accept|готово)$", (n.desc or n.text).strip(), re.I), 8)
        check("снимок с камеры — в карточке", until(lambda: at() == was + 5, 20), (at(), page.js("__seen"), front(), [n for n in screen() if n.text or n.desc][:20]))
    left = sh(f"ls /data/data/{APP}/cache/kit-media/camera /data/media/0/Android/data/{APP}/files/Pictures 2>/dev/null; true")
    check("на телефоне снимок с камеры не остался", ".jpg" not in left, left)
    touch(page, ".sheet .shot")
    until(lambda: page.js("!!document.querySelector('.viewer .slides img')"), 6)
    time.sleep(1)
    shot("11-просмотр")
    touch(page, ".viewer footer .btn", "Поделиться")
    check("«Поделиться» — окно телефона", until(lambda: re.search("chooser|resolver", front(), re.I), 8), front())
    time.sleep(1.5)
    check("самой «Доски» среди них нет", not find(lambda n: n.text.strip() == "Доска"), [n.text for n in screen() if n.text])
    shot("11-отдать")
    sh("input keyevent KEYCODE_BACK")
    time.sleep(1)
    page.js("document.querySelector('.viewer [aria-label=\"Закрыть\"]')?.click()")
    time.sleep(0.6)
    touch(page, ".sheet .btn.primary")
    home()


def paper(page):
    step("Печать")
    import fitz

    def go(what, name):
        """Печатает открытый лист в PDF — так же, как на принтер, — и возвращает его."""
        touch(page, ".sheet.print .btn.primary")
        seen = until(lambda: "printspooler" in front(), 20)
        check(f"{what}: открылась печать телефона", seen, front())
        if not seen:
            return None
        # Принтера у телефона нет: выбираем «Сохранить как PDF».
        if until(lambda: find("Select a printer"), 6):
            tap("Select a printer", 4)
            tap("Save as PDF", 8)
        ready = until(lambda: find(lambda n: n.id.endswith("print_button")), 25)
        time.sleep(2)
        shot(f"11-печать-{name}")
        if not ready:
            print("  ", [n for n in screen() if n.text or n.desc][:30])
            return None
        tap(lambda n: n.id.endswith("print_button"), 5)
        until(lambda: "documentsui" in front().lower(), 15)
        time.sleep(1.5)
        tap(lambda n: n.id.endswith("button1") or n.text.strip().lower() in ("save", "сохранить"), 10)
        path = until(lambda: next(iter(sh("find /sdcard/Download /sdcard/Documents -name '*.pdf' 2>/dev/null").strip().splitlines()), None), 20)
        check(f"{what}: сохранён PDF", path, front())
        if not path:
            return None
        time.sleep(1)
        local = os.path.join(SHOTS, "лист.pdf")
        with open(local, "wb") as f:
            f.write(adb("exec-out", f"cat '{path}'", binary=True))
        sh(f"rm '{path}'")
        doc = fitz.open(local)
        for i, sheet in enumerate(doc):
            sheet.get_pixmap(dpi=80).save(os.path.join(SHOTS, f"11-лист-{name}-{i + 1}.png"))
        return doc

    launch(page)
    touch(page, "[aria-label='Ещё']")
    touch(page, "[role=menuitem]", "Напечатать день")
    until(lambda: page.js("document.querySelectorAll('.print-view .pp').length") > 0, 8)
    time.sleep(1.5)
    shot("11-печать")
    doc = go("день", "день")
    if doc:
        size = [round(x / 72 * 25.4) for x in doc[0].rect[2:]]
        check("день: одна страница A4", (len(doc), size) == (1, [210, 297]), (len(doc), size))
        text = doc[0].get_text().replace("\xa0", " ")
        check("день: дела на месте", "Купить ёлку" in text and "Забрать посылку" in text, text[:300])
    launch(page)
    until(lambda: page.js("!!document.querySelector('.sheet.print')"), 5)
    for name in ("Неделя", "A5", "Чёрно-белая"):
        touch(page, ".sheet.print .seg button", name)
    time.sleep(1.5)
    doc = go("неделя", "неделя")
    if doc:
        size = [round(x / 72 * 25.4) for x in doc[0].rect[2:]]
        check("неделя: одна страница A5 на боку", (len(doc), size) == (1, [210, 148]), (len(doc), size))
        pix = doc[0].get_pixmap(dpi=60)
        off = max(max(p) - min(p) for p in (pix.pixel(x, y) for x in range(0, pix.width, 2) for y in range(0, pix.height, 2)))
        check("неделя: ни одного цвета", off <= 6, off)
    launch(page)
    page.js("document.querySelector('.sheet.print [aria-label=\"Закрыть\"]')?.click()")
    home()


def details(page):
    step("Подпункты, метки, поиск и наборы — пальцем и клавиатурой телефона")
    launch(page)
    touch(page, ".entry .extras")
    # `input text` умеет только латиницу — заодно видно поиск в транслите.
    touch(page, ".sheet .sub-new")
    for word in ["Izmerit", "Zakazat"]:
        sh(f"input text {word}")
        sh("input keyevent KEYCODE_ENTER")
    time.sleep(1)
    touch(page, ".sheet .sub .mark")
    touch(page, ".sheet .tag-new")
    sh("input text dom")
    shot("11-карточка")
    # Пишут метку и сразу «Готово»: нажатие не теряется, а метка записывается.
    touch(page, ".sheet .btn.primary")
    line = until(lambda: next((x for x in page.lines() if x["subs"]), None), 8) or {}
    check("подпункты и отметка записаны", [(s["text"], s["done"]) for s in line.get("subs", [])] == [("Izmerit", True), ("Zakazat", False)], line)
    check("метка тоже, и карточка закрылась", line.get("tags") == ["dom"] and page.js("!document.querySelector('.sheet')"), line)
    check("на странице — 1/2", until(lambda: page.js("[...document.querySelectorAll('.entry .extras .num')].map(e => e.textContent).join()") == "1/2", 6))
    shot("11-доска")
    # Телефон из заметки — сразу в звонилке, номер уже набран.
    page.call("line_change", id=line["id"], patch={"note": "Мастер Олег, 8 912 345-67-89"}, next=False, session=None)
    page.js("location.reload()")
    time.sleep(3)
    page.connect()
    touch(page, ".entry .extras")
    touch(page, ".sheet .linkchip")
    check("телефон из заметки — в звонилке", until(lambda: "dialer" in front(), 10) and until(lambda: find(lambda n: "912" in n.text), 8), front())
    shot("11-звонилка")
    launch(page)
    touch(page, ".sheet .btn.primary")
    touch(page, ".datebtns [aria-label='Поиск']")
    touch(page, ".search-field input")
    sh("input text sozvon")
    found = "[...document.querySelectorAll('.fline .t')].map(e => e.textContent)"
    check("поиск: «sozvon» находит «созвон»", until(lambda: "созвон" in page.js(found), 10), page.js(found))
    time.sleep(1)
    shot("11-поиск")
    day = page.js("[...document.querySelectorAll('.fline')].find(e => e.textContent.startsWith('созвон')).querySelector('.when').textContent")
    touch(page, ".fline", "созвон")
    check("нажали — его страница, строка подсвечена", until(lambda: page.js("document.querySelector('.entry.flash .t')?.textContent") == "созвон", 5), (day, page.js("document.querySelector('.date')?.textContent")))
    sh("input keyevent KEYCODE_BACK")
    check("«Назад» возвращает на сегодня", until(lambda: page.js("document.querySelector('.date .dn')?.textContent") == str(int(page.today()[-2:])), 5) and APP in front(), front())
    sh(f"am start -a {APP}.OPEN -d doska://open/sets/ --es what sets --es day '' -n {APP}/.MainActivity")
    check("действие значка открывает «Наборы»", until(lambda: page.js("document.querySelector('.set .sec')?.textContent") == "Командировка", 8), page.js("document.querySelector('h1')?.textContent"))
    shot("11-наборы")
    touch(page, ".set .btn")
    touch(page, "[aria-label='Следующий месяц']")
    for n in (12, 14):
        touch(page, f".sheet .md:not(.other)[aria-label^='{n}']")
    time.sleep(1)
    shot("11-поставить")
    plan = page.js("document.querySelector('.setplan')?.textContent").replace("\xa0", " ")
    check("видно, что куда встанет", "12–14 янв" in plan and "пт, 15 янв" in plan, plan)
    touch(page, ".sheet .btn.primary")
    check("командировка — на своих днях", until(lambda: [x["text"] for x in page.lines("2027-01-13")] == ["Командировка"], 8), page.lines("2027-01-13"))
    check("и открыта её неделя", until(lambda: "Командировка" in (page.js("document.querySelector('.weekpage')?.textContent") or ""), 5))
    shot("11-неделя")
    touch(page, ".toast-btn", "Вернуть")
    check("«Вернуть» убирает всё разом", until(lambda: not page.lines("2027-01-13") and not page.lines("2027-01-15"), 8), page.lines("2027-01-13"))
    page.js("[...document.querySelectorAll('.bottomnav button')][0].click()")
    home()


def clocks(page):
    step("Часы, пояс, полночь (15, 17)")
    was = [a for a in alarms() if a[11:16] == "15:00"]
    sh("cmd alarm set-timezone Asia/Yekaterinburg")
    time.sleep(3)
    check("в другом поясе 15:00 осталось 15:00", [a for a in alarms() if a[11:16] == "15:00"] == was and was, (was, alarms()))
    sh("cmd alarm set-timezone Europe/Moscow")
    time.sleep(2)
    set_time("2026-12-25 23:59:48")
    home()
    check("после полуночи виджет показывает новый день", until(lambda: seek("26 декабря, суббота"), 60, 3))
    print("  перешёл:", now())
    shot("12-новый-день")
    set_time("2026-12-26 07:59:50")
    got = until(lambda: notices().get("morning"), 40)
    print("  утром:", got)
    check("утром — что на сегодня и что осталось", got and "Вчера осталось" in got[1], got)
    shade()
    shot("13-утро")
    tap("Всё на сегодня", 6)
    check("«Всё на сегодня» переносит", until(lambda: page.call("now", zone=None)["left"] == 0, 10), page.call("now", zone=None))
    shade(False)


def looks(page):
    step("Оформления и темы (20)")
    for look, paper in [("paper", "line"), ("board", "line"), ("plain", "line")]:
        # Оформление меняют в открытой «Доске»: спрятанную Android может и усыпить.
        launch(page)
        page.js(f"localStorage.setItem('doska.look', '{look}'); localStorage.setItem('doska.paper', '{paper}'); localStorage.setItem('doska.mode', 'system'); location.reload()")
        time.sleep(3)
        page.connect()
        for night in ["no", "yes"]:
            sh(f"cmd uimode night {night}")
            time.sleep(2)
            pages(4, f"14-{look}-{'тёмная' if night == 'yes' else 'светлая'}")
    sh("cmd uimode night no")


def pin(page):
    step("PIN-код (18)")
    page.call("pin_set", code="2580", current=None)
    check("текст пропал из виджета сразу", until(lambda: seek("Текст скрыт PIN-кодом"), 12, 1))
    shot("15-pin")
    check("и дел в нём не осталось", not find("Отметить:"), screen())
    page.call("pin_off", current="2580")
    check("PIN-код сняли — текст вернулся", until(lambda: seek("Отметить:"), 12, 1))


def reboot(page):
    step("Перезагрузка (14)")
    was, clock = alarms(), now()
    adb("reboot")
    time.sleep(5)
    subprocess.run(["adb", "wait-for-device", "shell", 'while [ "$(getprop sys.boot_completed)" != 1 ]; do sleep 1; done'], timeout=300)
    sh("input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard")
    check("«Доска» проснулась сама и поставила будильники", until(alarms, 120, 3), log("KitBg|BOOT_COMPLETED")[-10:])
    # Часы эмулятора после перезагрузки — часы компьютера: возвращаем те, что были.
    adb("root")
    time.sleep(2)
    adb("wait-for-device")
    set_time(clock)
    check("те же, что до перезагрузки", until(lambda: alarms() == was, 30, 2), (was, alarms()))
    check("окно «Доски» при этом не запускалось", not sh(f"pidof {APP}").strip(), sh(f"ps -A | grep {APP}"))
    home()
    check("виджеты на месте", until(lambda: seek("Отметить:"), 30, 2))
    print("  уведомления:", notices())
    pages(3, "16-перезагрузка")


def update(page, apk):
    step("Обновление «Доски»")
    was = alarms()
    print(" ", adb("install", "-r", apk, timeout=300).strip())
    check("будильники после обновления — сами", until(lambda: alarms() == was and was, 40, 1), (was, alarms()))


def resize():
    step("Размер виджета (19)")
    home()
    if not seek("Отметить:"):
        return check("виджет «День» на экране", False)
    count = lambda: len([n for n in screen() if n.desc.startswith(("Отметить:", "Снять отметку:"))])  # noqa: E731
    was = count()
    box = frame(find("Отметить:"))
    if not box:
        return check("рамка виджета нашлась", False)
    a, b, c, d = box
    x = (a + c) // 2
    sh(f"input swipe {x} {d - 60} {x} {d - 60} 1200")
    time.sleep(1)
    shot("17-рамка")
    sh(f"input swipe {x} {d} {x} {b + (d - b) // 2} 1200")
    time.sleep(2)
    home()
    seek("25 декабря" if find("25 декабря") else "26 декабря")
    shot("18-сжат")
    print("  дел в виджете было", was, "стало", count())
    check("сжали — строк меньше", 0 < count() < was, (was, count()))


def totals(page):
    step("Итоги и фильтр: вечер воскресенья и 31 декабря, свои слова, воронка (50, 52, 58–63)")
    launch(page)
    sunday = "2026-12-27"
    page.call("reminders_set", change={"prefs": {"on": True, "morning": None, "evening": "21:00", "open": False}})
    packed = page.add(sunday, "Собрать вещи", kind="task", ink="own")
    page.add(sunday, "Проверить билеты", kind="task", ink="work")
    page.call("line_mark", id=packed, mark="done", session=None)

    def ask(term, a, b):
        return page.call("stats", ask={"term": term, "from": a, "to": b, "before": [a, a]})

    def count(*days):
        of = [d[ink] for d in ask(*days)["days"] for ink in ("own", "work")]
        return [sum(x["done"] for x in of), sum(sum(x.values()) for x in of)]

    def shown():
        """Срок, заголовок и числа на экране."""
        term, title, big = page.js("['.stathead .seg .on', '.date.range', '.st-big'].map(s => document.querySelector(s)?.textContent ?? '')")
        return term, title.replace("\xa0", " "), [int(x) for x in re.findall(r"\d+", big)]

    def evening(day, name, numbers):
        """Вечером в этот день: уведомление со счётом; кнопка «Итоги» нажата."""
        home()
        sh(f"am kill {APP}")
        set_time(f"{day} 20:59:50")
        want = "За {} сделано {} из {}".format(name, *numbers)
        got = until(lambda: (n := notices().get("evening")) and want in n[1] and n, 40)
        print("  вечером:", got)
        check(f"вечером — «{want}»", got, notices())
        shade()
        unfold(want)
        shot(f"19-вечер-{name}")
        check("кнопка «Итоги» есть", tap(lambda n: n.text == "Итоги", 8))
        page.connect()

    week, month = count("week", "2026-12-21", sunday), count("month", "2026-12-01", "2026-12-31")
    evening(sunday, "неделю", week)
    got = until(lambda: (s := shown())[0] == "Неделя" and s[2] and s, 15)
    check("она открывает итоги этой недели, числа те же", got and got[1].startswith("21–27 дек") and got[2] == week, (shown(), week))
    time.sleep(1)
    shot("19-итоги-недели")
    # Мимо поля буквы стали бы клавишами «Доски».
    if touch(page, ".st-words textarea"):
        sh("input text 'Bilety%skupil,%sveschi%ssobral'")
    said = lambda: [w["text"] for w in ask("week", "2026-12-21", sunday)["words"]]  # noqa: E731
    check("свои слова записались сами", until(lambda: said() == ["Bilety kupil, veschi sobral"], 8), said())
    shot("19-слова")
    page.js("document.activeElement.blur()")
    time.sleep(1)
    # Первое «Назад» может только убрать клавиатуру.
    for _ in range(2):
        if page.js("!!document.querySelector('.stathead')"):
            sh("input keyevent KEYCODE_BACK")
            time.sleep(1)
    check("«Назад» — страница дня, «Доска» не свернулась", page.js("!!document.querySelector('.leaf .rows')") and APP in front(), front())
    until(lambda: page.js("document.querySelector('.date .dn')?.textContent") == "27", 5)

    touch(page, ".filter-btn")
    check("воронка открывает окно снизу", until(lambda: page.js("!!document.querySelector('.sheet.filter')"), 5))
    touch(page, ".sheet.filter .chip", "Рабочее")
    rows = lambda: page.js("[...document.querySelectorAll('.leaf .entry')].map(e => [e.querySelector('.t').textContent, e.classList.contains('work')])")  # noqa: E731
    check("страница над ним — уже только рабочее", until(lambda: (r := rows()) and all(x[1] for x in r), 5), rows())
    shot("19-фильтр")
    touch(page, ".sheet.filter .btn.primary")
    strip = lambda: (page.js("document.querySelector('.sift')?.textContent") or "").replace("\xa0", " ")  # noqa: E731
    check("полоска говорит, что показано и сколько скрыто", until(lambda: re.match(r"Только рабочее\. Скрыто \d", strip()), 5), strip())
    shot("19-отобрано")
    if page.call("reminders")["phone"]["widgets"]:
        home()
        check("виджет фильтра не замечает", seek("Собрать вещи"), [n for n in screen() if n.desc][:20])
    home()
    sh(f"am kill {APP}")
    launch(page)
    check("после перезапуска видно всё", until(rows, 10) and not strip() and any(not x[1] for x in rows()), (strip(), rows()))

    evening("2026-12-31", "декабрь", month)
    got = until(lambda: (s := shown())[0] == "Месяц" and s[2] and s, 15)
    check("она открывает итоги месяца", got and got[1] == "Декабрь 2026" and got[2] == month, (shown(), month))
    check("в них — и слова недели", until(lambda: "Bilety kupil" in page.js("document.querySelector('.st-words')?.textContent ?? ''"), 5), page.js("document.querySelector('.st-words')?.textContent"))
    time.sleep(1)
    shot("19-итоги-месяца")


def front():
    return re.search(r"topResumedActivity=.*", sh("dumpsys activity activities")).group(0)


def launch_quietly(page):
    """Открывает «Доску» и прячет: проверке нужен её экран, а человек смотрит на шторку."""
    launch(page)
    home()


def seek(what):
    """Находит на страницах главного экрана: слева направо."""
    n = find(what)
    if n:
        return n
    home()
    for _ in range(4):
        n = find(what)
        if n:
            return n
        turn()
    return None


def turn():
    """Следующая страница главного экрана."""
    w, h = map(int, re.findall(r"(\d+)x(\d+)", sh("wm size"))[-1])
    sh(f"input swipe {w * 3 // 4} {h // 2} {w // 4} {h // 2} 400")
    time.sleep(1.2)


def pages(count, name):
    """Снимки страниц главного экрана слева направо; остаётся на первой."""
    home()
    for i in range(count):
        shot(f"{name}-{i + 1}")
        turn()
    home()


def log(pattern):
    return [x for x in adb("logcat", "-d", "-v", "brief").split("\n") if re.search(pattern, x)]


def result():
    print(f"\n{passed} верно, {len(failed)} нет" + (": " + "; ".join(failed) if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    try:
        main(sys.argv[1], sys.argv[2:])
    finally:
        shot("конец")
        print("\n".join(log("AndroidRuntime|KitBg|FATAL")[-60:]))
    sys.exit(result())
