// Открывает сборку/веб на экране телефона двумя путями: WebGL (старые браузеры) и WebGPU (новые).
// WebGPU строже проверяет шейдеры, поэтому ошибка может быть только в нём.
//
// Нужен Playwright. Запуск: node инструменты/проверить-веб.cjs [папка для снимков]
const { chromium, devices } = require("playwright");
const http = require("http"), fs = require("fs"), path = require("path"), os = require("os");
const root = path.join(__dirname, "..", "сборка", "веб"), out = process.argv[2] || os.tmpdir();
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
const ways = {
  webgl: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"],
  webgpu: ["--headless=new", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader", "--enable-features=Vulkan,WebGPU", "--use-vulkan=swiftshader", "--ignore-gpu-blocklist"],
};

const server = http.createServer((ask, answer) => {
  const file = path.join(root, path.basename(ask.url.split("?")[0]) || "index.html");
  if (!fs.existsSync(file)) return answer.writeHead(404).end();
  answer.writeHead(200, { "content-type": types[path.extname(file)] || "text/plain" });
  fs.createReadStream(file).pipe(answer);
});

async function check(way) {
  const browser = await chromium.launch({ args: ways[way], ...(way === "webgpu" && { executablePath: "/opt/pw-browsers/chromium" }) });
  const context = await browser.newContext({ ...devices["Pixel 7"], deviceScaleFactor: 1 });
  // Эмулятор отдаёт этот размер без учёта плотности экрана, настоящий телефон отдаёт верно.
  await context.addInitScript(() => {
    delete ResizeObserverEntry.prototype.devicePixelContentBoxSize;
    // Холст WebGPU виден только сразу после рисования, обычный снимок его не ловит: копируем сами.
    if (!window.GPUQueue) return;
    const submit = GPUQueue.prototype.submit;
    GPUQueue.prototype.submit = function (...all) {
      submit.apply(this, all);
      const from = document.getElementById("genofond");
      if (!window.grab || !from?.width) return;
      const copy = Object.assign(document.createElement("canvas"), { width: from.width, height: from.height });
      const paint = copy.getContext("2d");
      paint.drawImage(from, 0, 0);
      const pixels = paint.getImageData(0, 0, copy.width, copy.height).data, colors = new Set();
      for (let i = 0; i < pixels.length; i += 2048) colors.add(pixels[i] << 16 | pixels[i + 1] << 8 | pixels[i + 2]);
      if (colors.size > (window.shot?.colors || 0)) window.shot = { colors: colors.size, url: copy.toDataURL("image/png") };
    };
  });
  const page = await context.newPage(), problems = [];
  const note = text => { if (!/404|No available adapters|GL Driver/.test(text)) problems.push(text.slice(0, 700)); };
  page.on("pageerror", e => note(String(e)));
  page.on("console", m => { if (m.type() !== "log" && m.type() !== "info") note(m.text()); });
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.waitForFunction(() => document.documentElement.dataset.app, null, { timeout: 40000 }).catch(() => problems.push("не запустился за 40 секунд"));
  await page.waitForTimeout(3000);
  const state = await page.evaluate(() => document.documentElement.dataset.app);
  if (way === "webgpu" && !(await page.evaluate(async () => !!(await navigator.gpu?.requestAdapter())))) problems.push("WebGPU в этом браузере нет, путь не проверен");
  const file = path.join(out, `веб-${way}.png`);
  if (way === "webgpu") {
    await page.evaluate(() => { window.grab = true; });
    await page.waitForTimeout(3000);
    const shot = await page.evaluate(() => window.shot);
    if (!shot || shot.colors < 50) problems.push("кадр пустой");
    if (shot) fs.writeFileSync(file, Buffer.from(shot.url.split(",")[1], "base64"));
  } else {
    await page.screenshot({ path: file });
  }
  await browser.close();
  console.log(`${way}: ${state}, ${problems.length ? "ошибки:\n" + problems.slice(0, 3).join("\n") : "ошибок нет"}`);
  return state === "ready" && !problems.length;
}

server.listen(0, async () => {
  const good = await Promise.all(Object.keys(ways).map(check));
  server.close();
  process.exit(good.every(Boolean) ? 0 : 1);
});
