// Renders assets/social-preview.png from site/social-preview.html and the dots of the built site.
//   python3 -I site/build.py && cd app && node ../site/social-preview.mjs
// PW_CHANNEL=chrome uses the installed Chrome instead of Playwright's own browser.
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
const root = new URL("../", import.meta.url);
const { chromium } = createRequire(process.cwd() + "/")("playwright");
const raster = readFileSync(new URL("target/site/index.html", root), "utf8").match(/<svg viewBox.*?<\/svg>/s)[0];
const browser = await chromium.launch({ channel: process.env.PW_CHANNEL });
const page = await browser.newPage({ viewport: { width: 1280, height: 640 } });
await page.setContent(readFileSync(new URL("site/social-preview.html", root), "utf8").replace('<div id="raster"></div>', raster));
await page.screenshot({ path: new URL("assets/social-preview.png", root).pathname });
await browser.close();
