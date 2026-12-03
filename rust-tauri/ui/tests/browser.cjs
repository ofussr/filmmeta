// Frontend interaction checks with a mocked Tauri bridge. Native checks run separately.
const { chromium } = require('playwright');
const http = require('node:http');
const fs = require('node:fs/promises');
const path = require('node:path');
const assert = require('node:assert/strict');

(async () => {
  const root = path.resolve(__dirname, '..');
  const output = path.resolve(__dirname, '../../artifacts/ui');
  await fs.mkdir(output, { recursive: true });
  const fields = JSON.parse(await fs.readFile(path.join(root, 'catalog/fields.json')));
  const mime = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml' };
  const server = http.createServer(async (request, response) => {
    try {
      const file = path.resolve(root, '.' + decodeURIComponent(request.url.split('?')[0] === '/' ? '/index.html' : request.url.split('?')[0]));
      if (!file.startsWith(root + path.sep)) throw new Error('Forbidden');
      response.setHeader('Content-Type', mime[path.extname(file)] || 'application/octet-stream');
      response.end(await fs.readFile(file));
    } catch { response.writeHead(404); response.end(); }
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  let browser;
  try {
    browser = await chromium.launch({ headless: true, ...(process.env.FILMMETA_CHROMIUM ? { executablePath: process.env.FILMMETA_CHROMIUM } : {}) });
    const page = await browser.newPage({ viewport: { width: 1280, height: 820 } });
    const pageErrors = [];
    page.on('pageerror', error => pageErrors.push(String(error)));
    await page.addInitScript(({ fields }) => {
      window.testPaths = ['/Фото/кадр 01.jpg', '/Фото/broken.tif', '/Фото/<img src=x onerror=alert(1)>.dng'];
      window.testCalls = [];
      window.testDelay = 0;
      window.__TAURI__ = { core: { invoke: async (command, args) => {
        if (command === 'bootstrap') return { version: '1.0.0-alpha.1', fields };
        if (command === 'choose_files') {
          if (window.testPickerError) throw 'File picker failed';
          return window.testPaths;
        }
        if (command === 'read_image') {
          window.testCalls.push(args.path);
          await new Promise(resolve => setTimeout(resolve, window.testDelay));
          if (args.path.endsWith('broken.tif')) throw 'Invalid TIFF header';
          return { path: args.path, format: 'JPEG', isDng: false, warnings: [],
            values: Object.fromEntries(fields.map(field => [field.id, field.id === 'film.name' ? 'HP5 PLUS' : field.id === 'camera.model' ? 'Nikon F80S' : ''])),
            sources: { 'film.name': 'Xmp.fm.FilmName', 'camera.model': 'Xmp.AnalogExif.Model' } };
        }
        throw new Error(command);
      } } };
    }, { fields });
    await page.goto(`http://127.0.0.1:${server.address().port}/`);
    await page.waitForFunction(() => document.getElementById('version').textContent.includes('alpha'));
    assert.equal(await page.locator('#choose').textContent(), 'Добавить фотографии');
    await page.locator('#choose').click();
    await page.waitForFunction(() => document.getElementById('status').textContent.includes('Ошибок: 1'));
    assert.equal(await page.locator('.file-item').count(), 3);
    assert.equal(await page.locator('dd').count(), 14);
    assert.match(await page.locator('[data-field="film.name"]').textContent(), /HP5 PLUS/);
    assert.equal(await page.locator('[data-field="film.name"] .source').textContent(), 'Xmp.fm.FilmName');
    await page.locator('#sources').uncheck();
    assert.equal(await page.locator('.source').count(), 0);
    await page.locator('#sources').check();
    await page.locator('#all-fields').check();
    assert.equal(await page.locator('dd').count(), 29);
    await page.locator('#all-fields').uncheck();
    await page.screenshot({ path: path.join(output, 'reader-ru-light.png') });
    if (process.env.CI) console.log('FILMMETA_UI_PREVIEW ' + (await fs.readFile(path.join(output, 'reader-ru-light.png'))).toString('base64'));
    await page.locator('#language').selectOption('en');
    assert.equal(await page.locator('#choose').textContent(), 'Add photographs');
    assert.match(await page.locator('[data-field="film.name"]').textContent(), /HP5 PLUS/);
    await page.locator('#theme').selectOption('dark');
    assert.equal(await page.locator('html').getAttribute('data-theme'), 'dark');
    await page.screenshot({ path: path.join(output, 'reader-en-dark.png') });
    await page.locator('.file-item').nth(1).click();
    assert.match(await page.locator('#metadata').textContent(), /Invalid TIFF header/);
    assert.equal(await page.locator('dd').count(), 0, 'failed file must not display previous values');
    await page.locator('.file-item').nth(2).click();
    assert.match(await page.locator('#detail-title').textContent(), /<img/);
    assert.equal(await page.locator('#detail-title img').count(), 0, 'file name must remain text');
    await page.locator('.file-item').first().focus();
    await page.keyboard.press('ArrowDown');
    assert.match(await page.locator('.file-item:focus').textContent(), /broken.tif/);
    await page.keyboard.press('Enter');
    assert.equal(await page.locator('dd').count(), 0);
    await page.locator('#search').fill('кадр');
    assert.equal(await page.locator('.file-item').count(), 1);
    await page.locator('#search').fill('missing');
    assert.equal(await page.locator('#no-files').textContent(), 'No matching files.');
    await page.locator('#search').fill('');
    await page.locator('#choose').click();
    await page.waitForFunction(() => !document.getElementById('choose').disabled);
    assert.equal(await page.locator('.file-item').count(), 3, 'repeat import must not duplicate paths');
    await page.locator('#about-open').click();
    assert.equal(await page.locator('#about').evaluate(element => element.open), true);
    assert.match(await page.locator('#about-version').textContent(), /1.0.0-alpha.1/);
    await page.keyboard.press('Escape');
    await page.evaluate(() => { window.testPaths = []; });
    await page.locator('#choose').click();
    await page.waitForFunction(() => !document.getElementById('choose').disabled);
    assert.doesNotMatch(await page.locator('#status').textContent(), /^Reading/);
    await page.locator('#clear').click();
    assert.equal(await page.locator('.file-item').count(), 0);
    assert.equal(await page.locator('dd').count(), 0);
    await page.evaluate(() => { window.testPaths = ['/Фото/one.jpg', '/Фото/two.jpg', '/Фото/three.jpg']; window.testDelay = 300; window.testCalls = []; });
    await page.locator('#choose').click();
    await page.waitForFunction(() => window.testCalls.length === 1);
    await page.locator('#cancel').click();
    await page.waitForFunction(() => !document.getElementById('choose').disabled);
    assert.equal(await page.evaluate(() => window.testCalls.length), 1, 'stop must prevent the next file read');
    assert.equal(await page.locator('.file-item.pending').count(), 2);
    await page.evaluate(() => { window.testDelay = 0; });
    await page.locator('#choose').click();
    await page.waitForFunction(() => !document.getElementById('choose').disabled);
    assert.equal(await page.locator('.file-item.ready').count(), 3, 'adding the paths again resumes unread files');
    await page.evaluate(() => { window.testPickerError = true; });
    await page.locator('#choose').click();
    await page.waitForFunction(() => !document.getElementById('choose').disabled);
    assert.match(await page.locator('#metadata').textContent(), /File picker failed/);
    assert.equal(await page.locator('dd').count(), 0);
    assert.deepEqual(pageErrors, []);
    await fs.writeFile(path.join(output, 'interaction-checks.txt'), 'Passed: default/all fields, sources, RU/EN, light/dark, read error clears values, safe text rendering, keyboard selection, search, duplicate import, About, picker cancellation, stop/resume, picker error.\nThese checks use a mocked Tauri bridge; native application smoke tests are separate.\n');
    console.log('Frontend interaction checks passed (mock Tauri bridge).');
  } finally { await browser?.close(); await new Promise(resolve => server.close(resolve)); }
})().catch(error => { console.error(error); process.exitCode = 1; });
