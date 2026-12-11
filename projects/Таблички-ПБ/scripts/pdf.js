// HTML со страницами-табличками -> PDF через Chromium (Playwright).
// Шрифты встраиваются в PDF. Размер страницы берётся из CSS @page.
const { chromium } = require('playwright');
(async () => {
  const [html, pdf] = process.argv.slice(2);
  const browser = await chromium.launch();
  const page = await browser.newPage();
  await page.goto('file://' + html, { waitUntil: 'load' });
  await page.evaluate(() => document.fonts.ready);
  const ok = await page.evaluate(() =>
    ['90px Arial', "68px 'DejaVu Sans'"].map(f => document.fonts.check(f, 'Ж')));
  if (ok.includes(false)) { console.error('Шрифт не загрузился:', ok); process.exit(1); }
  await page.pdf({ path: pdf, preferCSSPageSize: true, printBackground: true });
  await browser.close();
})();
