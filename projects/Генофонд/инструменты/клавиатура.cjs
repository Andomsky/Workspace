// Появится ли на телефоне клавиатура. Телефон показывает её, только если настоящее видимое поле получило фокус прямо внутри
// касания. Здесь редактор открыт в чужой рамке, как в приложении Claude, и каждое поле нажимаем пальцем.
//
// Нужен Playwright и сборка/веб. Запуск: node инструменты/клавиатура.cjs [папка для снимков] [число|персонаж|ген|семья|компьютер]
const { chromium, devices } = require("playwright");
const http = require("http"), fs = require("fs"), path = require("path");
const root = path.join(__dirname, "..", "сборка", "веб"), out = process.argv[2];
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
const page_ = `<!DOCTYPE html><meta name="viewport" content="width=device-width,initial-scale=1"><style>html,body,iframe{margin:0;width:100%;height:100%;border:0;display:block}</style>`;
const serve = answer => http.createServer(answer);
const files = serve((ask, answer) => {
  const file = path.join(root, path.basename(ask.url.split("?")[0]) || "index.html");
  if (!fs.existsSync(file)) return answer.writeHead(404).end();
  answer.writeHead(200, { "content-type": types[path.extname(file)] || "text/plain" });
  fs.createReadStream(file).pipe(answer);
});

files.listen(0, () => {
  const inner = files.address().port;
  // Рамка с другого адреса и с ограничениями, как у страниц Claude.
  const outer = serve((_, answer) => answer.writeHead(200, { "content-type": "text/html" }).end(`${page_}<iframe sandbox="allow-scripts allow-same-origin allow-forms" src="http://localhost:${inner}/"></iframe>`));
  outer.listen(0, () => run(outer.address().port, () => { files.close(); outer.close(); }));
});

async function run(port, close) {
  const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
  // На компьютере всё по-старому: число пишут прямо на месте, поле страницы не открывается.
  const computer = process.argv[3] === "компьютер";
  const context = await browser.newContext(computer ? { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 } : { ...devices["Pixel 7"], deviceScaleFactor: 1 });
  await context.addInitScript(() => {
    delete ResizeObserverEntry.prototype.devicePixelContentBoxSize;
    // Записываем каждый фокус: на чём он, внутри какого события и видно ли это поле.
    window.seen = [];
    const focus = HTMLElement.prototype.focus;
    HTMLElement.prototype.focus = function (...how) {
      focus.apply(this, how);
      if (!/^(INPUT|TEXTAREA)$/.test(this.tagName)) return;
      const box = this.getBoundingClientRect(), shown = box.width > 40 && box.height > 20 && getComputedStyle(this).opacity !== "0";
      window.seen.push({ id: this.id || "невидимое поле библиотеки", inside: window.event?.type || "вне касания", active: navigator.userActivation.isActive, shown });
    };
  });
  const page = await context.newPage();
  page.on("pageerror", e => { process.exitCode = 1; console.log("Ошибка на странице:", String(e).slice(0, 300)); });
  await page.goto(`http://127.0.0.1:${port}/`);
  const frame = page.frames().find(f => f.url().includes("localhost")) || await page.waitForEvent("frameattached");
  await frame.waitForFunction(() => document.documentElement.dataset.app, null, { timeout: 40000 });
  await page.waitForTimeout(1500);
  const state = () => frame.evaluate(async () => JSON.parse((await import("./genofond_editor.js")).state() || "{}"));
  const shot = name => out ? page.screenshot({ path: path.join(out, `${name}.png`) }) : null;
  const tap = async (x, y, wait = 700) => { await page.touchscreen.tap(x, y); await page.waitForTimeout(wait); };
  // Нажать на поле, вписать текст и закрыть поле: Enter или кнопкой «Готово».
  async function type(title, [x, y], text, { enter = true, before } = {}) {
    if (before) await before();
    await frame.evaluate(() => { window.seen = []; });
    await tap(x, y);
    const look = await frame.evaluate(() => ({ seen: window.seen, open: !document.getElementById("type")?.hidden, on: document.activeElement.id, mode: document.activeElement.inputMode, label: document.getElementById("what")?.textContent }));
    await shot(title);
    const first = look.seen[0];
    const good = look.open && first && first.shown && first.active && /pointerup|touchend|click/.test(first.inside);
    console.log(`${good ? "есть клавиатура " : "НЕТ КЛАВИАТУРЫ "} | ${title}: ${look.open ? `поле «${look.label}», ${look.mode === "decimal" ? "цифры" : "буквы"}` : "поле не открылось"}; фокус: ${look.seen.map(s => `${s.id}, ${s.inside}`).join("; ") || "не был"}`);
    if (!good) { process.exitCode = 1; return; }
    await page.keyboard.type(text);
    enter ? await page.keyboard.press("Enter") : await page.touchscreen.tap(360, 64);
    await page.waitForTimeout(900);
  }
  const check = (title, was, want) => { const ok = was === want; if (!ok) process.exitCode = 1; console.log(`${ok ? "записалось" : "НЕ ЗАПИСАЛОСЬ"}: ${title} = ${was}`); };

  // Сцены не зависят друг от друга: их можно гонять рядом, каждую своим запуском.
  const scenes = {
    async число() {
      await type("возраст", [346, 545], "35");
      await page.waitForTimeout(3200);
      check("возраст", (await state()).person?.age, 35);
    },
    async персонаж() {
      await type("имя", [180, 118], "Ярослава", { enter: false, before: () => tap(380, 32) });
      await type("код", [206, 300], "проверка", { enter: false });
      await shot("окно-персонажей");
      await page.waitForTimeout(3200);
      check("имя", (await state()).person?.name, "Ярослава");
    },
    async ген() {
      await type("имя-гена", [206, 153], "Мой подбородок", { before: async () => { await tap(211, 452); await tap(324, 544); } });
      await shot("новый-ген");
      await type("поиск", [288, 498], "скул", { before: async () => { await tap(363, 49); await tap(134, 497); } });
      await shot("найдено");
    },
    async семья() {
      await type("имя-в-семье", [206, 723], "Ярослава", { before: () => tap(150, 452, 1500) });
      await page.waitForTimeout(3200);
      check("имя", (await state()).person?.name, "Ярослава");
    },
  };
  if (computer) {
    await shot("компьютер");
    const [x, y] = (process.argv[4] || "1214,216").split(",").map(Number);
    await page.mouse.click(x, y);
    await page.waitForTimeout(900);
    await page.keyboard.press("Control+A");
    await page.keyboard.type("41");
    await shot("компьютер-число");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(3600);
    check("возраст мышью", (await state()).person?.age, 41);
    check("поле страницы закрыто", await frame.evaluate(() => document.getElementById("type").hidden), true);
  } else for (const [name, scene] of Object.entries(scenes)) if (!process.argv[3] || process.argv[3] === name) await scene();
  await browser.close();
  close();
}
