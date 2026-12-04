// Screenshot a variation's screens: node design/variations/shared/shot.mjs <variation> [hash ...]
// Writes design/variations/<variation>/shots/<hash>.png at 1280x800 (and prints console errors).
import path from 'node:path';
import fs from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { createRequire } from 'node:module';

const here = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(path.join(here, '..', '..', '..', 'e2e', 'package.json'));
const { chromium } = require('playwright-core');

const [variation, ...hashes] = process.argv.slice(2);
const file = path.join(here, '..', variation, 'index.html');
const out = path.join(here, '..', variation, 'shots');
fs.mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ channel: 'msedge' });
const page = await browser.newPage({ viewport: { width: Number(process.env.W || 1280), height: Number(process.env.H || 800) } });
page.on('console', (m) => { if (m.type() === 'error') console.log('[console] ' + m.text()); });
page.on('pageerror', (e) => console.log('[pageerror] ' + e.message));
for (const h of hashes.length ? hashes : ['']) {
  await page.goto(pathToFileURL(file).href + (h ? '#' + h : ''));
  await page.waitForTimeout(700);
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
  if (wide) console.log(`[wide] #${h} scrolls sideways`);
  await page.screenshot({ path: path.join(out, (h || 'home') + (process.env.W ? '-' + process.env.W : '') + '.png') });
  console.log('shot ' + (h || 'home'));
}
await browser.close();
