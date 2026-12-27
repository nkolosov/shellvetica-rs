import { chromium } from "playwright";
import assert from "node:assert/strict";

const browser = await chromium.launch({ headless: true });
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));

  await page.goto("http://127.0.0.1:8000/web/", { waitUntil: "networkidle" });
  await page.locator("#font").setInputFiles("web/Shellvetica.ttf");
  await page.waitForFunction(() => document.querySelector("#status")?.textContent?.startsWith("Loaded "));

  const singleLine = await page.evaluate(() => ({
    glyphCount: document.querySelectorAll("#glyphs svg path").length,
    trace: document.querySelector("#trace").textContent,
    compatibility: document.querySelector("#compat").textContent,
    viewBox: document.querySelector("#glyphs svg")?.getAttribute("viewBox"),
    bounds: (() => {
      const svg = document.querySelector("#glyphs svg");
      return svg ? (() => { const b = svg.getBBox(); return { x:b.x, y:b.y, width:b.width, height:b.height }; })() : null;
    })()
  }));
  assert(singleLine.glyphCount > 0, "single-line sample must render outline paths");
  assert.match(singleLine.trace, /glyph_count/);
  assert.match(singleLine.compatibility, /Width parity/);
  assert(singleLine.bounds && singleLine.bounds.width > 0 && singleLine.bounds.height > 0, "single-line SVG must have visible bounds");
  assert(singleLine.viewBox, "single-line SVG must have a viewBox");

  const multiline = ["$ help \\", "$ version \\"].join("\n");
  await page.locator("#source").fill(multiline);
  await page.waitForFunction(() => document.querySelector("#glyphs svg path") !== null);
  const multi = await page.evaluate(() => {
    const svg = document.querySelector("#glyphs svg");
    const box = svg.getBBox();
    return {
      pathCount: svg.querySelectorAll("path").length,
      compatibility: document.querySelector("#compat").textContent,
      viewBox: { width: svg.viewBox.baseVal.width, height: svg.viewBox.baseVal.height },
      bounds: { x:box.x, y:box.y, width:box.width, height:box.height }
    };
  });
  assert(multi.pathCount > 0, "multiline sample must render outline paths");
  assert.match(multi.compatibility, /contains line breaks/);
  assert(multi.bounds.height > singleLine.bounds.height, "multiline SVG must allocate additional vertical space");
  assert(multi.viewBox.width > 0 && multi.viewBox.height > 0, "multiline SVG viewBox must be positive");
  assert.deepEqual(errors, [], "browser page must not throw JavaScript errors");

  console.log(JSON.stringify({ status: "passed", singleLine, multiline: {
    pathCount: multi.pathCount,
    compatibility: multi.compatibility,
    bounds: multi.bounds,
    viewBox: { width: multi.viewBox.width, height: multi.viewBox.height }
  }}));
} finally {
  await browser.close();
}
