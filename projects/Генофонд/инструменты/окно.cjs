// Открывает сборку/веб, нажимает кнопки по списку и снимает экран: так можно увидеть редактор без владельца.
//
// Нужен Playwright. Запуск: node инструменты/окно.cjs папка "шаг шаг ..." [широко]
// Без слова «широко» это телефон Pixel 7, с ним окно компьютера 1280×800. Переменная GENOFOND_SAVED=файл.json открывает сохранение
// редактора: готовую семью делает cargo run --release -p genofond-core --example family -- 5 6 0,0,2,2 редактор.
// Шаги через пробел, места в пикселях экрана:
//   x,y            нажать
//   т:x,y,x2,y2    провести пальцем или мышью
//   к:x,y,сколько  прокрутить колесом вниз, с минусом вверх
//   п:x,y,сколько  прокрутить колесом вправо
//   ж:секунды      подождать
//   с:имя          снять экран в папка/имя.png
const { chromium, devices } = require("playwright");
const http = require("http"), fs = require("fs"), path = require("path");
const root = path.join(__dirname, "..", "сборка", "веб");
const [out, steps = "", size] = process.argv.slice(2);
if (!out) throw new Error("Первым укажите папку для снимков");
const density = Number(process.env.GENOFOND_DENSITY || 1);             // 2 для снимков, которые увидит владелец
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

const server = http.createServer((ask, answer) => {
  const file = path.join(root, path.basename(ask.url.split("?")[0]) || "index.html");
  if (!fs.existsSync(file)) return answer.writeHead(404).end();
  answer.writeHead(200, { "content-type": types[path.extname(file)] || "text/plain" });
  fs.createReadStream(file).pipe(answer);
});

server.listen(0, async () => {
  const wide = size === "широко";
  const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
  const context = await browser.newContext(wide ? { viewport: { width: 1280, height: 800 }, deviceScaleFactor: density } : { ...devices["Pixel 7"], deviceScaleFactor: density });
  // Эмулятор отдаёт этот размер без учёта плотности экрана, настоящий телефон отдаёт верно.
  await context.addInitScript(() => { delete ResizeObserverEntry.prototype.devicePixelContentBoxSize; });
  if (process.env.GENOFOND_SAVED) {
    // Вместо личного хранилища владельца отдаём странице этот файл.
    const saved = JSON.parse(fs.readFileSync(process.env.GENOFOND_SAVED, "utf8"));
    await context.addInitScript(saved => {
      const doc = { get: async () => ({ exists: true, metadata: {}, data: () => ({ saved }) }), set: async () => {} };
      window.claude = { use: async name => name === "db" ? { doc: () => doc } : name === "user" ? { id: async () => "me" } : undefined };
    }, saved);
  }
  const page = await context.newPage();
  page.on("pageerror", e => { process.exitCode = 1; console.log("Ошибка на странице:", String(e).slice(0, 400)); });
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.waitForFunction(() => document.documentElement.dataset.app, null, { timeout: 40000 });
  await page.waitForTimeout(1500);
  for (const step of steps.split(/\s+/).filter(Boolean)) {
    const [kind, rest] = /^[а-я]:/.test(step) ? [step[0], step.slice(2)] : ["", step];
    const [x, y, x2, y2] = rest.split(",").map(Number);
    if (kind === "с") {
      await page.screenshot({ path: path.join(out, `${rest}.png`) });
    } else if (kind === "ж") {
      await page.waitForTimeout(x * 1000);
    } else if (kind === "т") {
      await page.mouse.move(x, y);
      await page.mouse.down();
      for (let i = 1; i <= 12; i++) {
        await page.mouse.move(x + (x2 - x) * i / 12, y + (y2 - y) * i / 12);
        await page.waitForTimeout(25);
      }
      await page.mouse.up();
      await page.waitForTimeout(600);
    } else if (kind === "к" || kind === "п") {
      await page.mouse.move(x, y);
      await page.mouse.wheel(kind === "п" ? x2 : 0, kind === "к" ? x2 : 0);
      await page.waitForTimeout(900);
    } else {
      await (wide ? page.mouse.click(x, y) : page.touchscreen.tap(x, y));
      await page.waitForTimeout(900);
    }
  }
  await browser.close();
  server.close();
});
