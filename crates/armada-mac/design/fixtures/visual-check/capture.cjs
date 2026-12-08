const { readFileSync, writeFileSync } = require('node:fs');
const { pathToFileURL } = require('node:url');
const { webkit } = require(process.env.ARMADA_PLAYWRIGHT || 'playwright');

async function main() {
  const [source, avatarFile, output] = process.argv.slice(2);
  const viewport = { width: 1440, height: 1024 };
  const browser = await webkit.launch(process.env.ARMADA_WEBKIT
    ? { executablePath: process.env.ARMADA_WEBKIT } : {});
  try {
    const page = await browser.newPage({ viewport, deviceScaleFactor: 1, reducedMotion: 'reduce' });
    // Context stays local. Reference source may load fonts and its stylesheet.
    const avatar = 'data:image/png;base64,' + readFileSync(avatarFile).toString('base64');
    async function load() {
      await page.goto(pathToFileURL(source).href);
      await page.evaluate(async image => {
        for (const img of document.querySelectorAll('#view-step2 img')) {
          img.src = image;
          await img.decode();
        }
        await document.fonts.ready;
      }, avatar);
    }
    async function capture(name, sample, reduced = false) {
      const parts = await page.evaluate(({ sample, reduced }) => {
        const result = {};
        const color = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
        function rgba(value) {
          color.clearRect(0, 0, 1, 1);
          color.fillStyle = value;
          color.fillRect(0, 0, 1, 1);
          return Array.from(color.getImageData(0, 0, 1, 1).data, channel => channel / 255);
        }
        function part(id, element, parent = null) {
          if (!element) throw new Error('Missing reference part ' + id);
          const { x, y, width, height } = element.getBoundingClientRect();
          const style = getComputedStyle(element);
          const number = value => parseFloat(value) || 0;
          result[id] = {
            parent, bounds: [x, y, width, height],
            font_weight: number(style.fontWeight),
            font_family: style.fontFamily.split(",")[0].trim().replace(/^["']|["']$/g, ""),
            font_size: number(style.fontSize),
            opacity: number(style.opacity),
            radii: ['TopLeft', 'TopRight', 'BottomRight', 'BottomLeft'].map(edge => number(style['border' + edge + 'Radius'])),
            borders: ['Top', 'Right', 'Bottom', 'Left'].map(edge => number(style['border' + edge + 'Width'])),
            border_color: rgba(style.borderTopColor),
            fill: rgba(style.backgroundColor),
          };
        }
        if (sample === null) {
          for (const card of document.querySelectorAll('#repo-list-grid > div')) {
            const title = card.querySelector(':scope > div > div > span');
            const id = 'repo.' + title.textContent.trim();
            part(id, card);
            part(id + '.title', title, id);
            part(id + '.footer', card.querySelector(':scope > div:last-child'), id);
          }
        } else {
          const scan = document.querySelector('#qm-scanning-card');
          // Freeze the CSS animations at the same timestamp used by the native fixture.
          for (const animation of scan.getAnimations({ subtree: true })) {
            animation.pause();
            animation.currentTime = reduced ? 0 : sample;
          }
          part('scan', scan);
          part('scan.radar', scan.querySelector('.animate-qm-radar'), 'scan');
          part('scan.avatar', scan.querySelector('img'), 'scan');
          part('scan.spyglass', scan.querySelector('.animate-qm-spyglass'), 'scan');
        }
        return result;
      }, { sample, reduced });
      await page.screenshot({ path: output + '/' + name + '.png' });
      writeFileSync(output + '/' + name + '.json', JSON.stringify({
        version: 1, viewport: [viewport.width, viewport.height], parts,
      }));
    }
    await load();
    await capture('setup', null);
    for (const reduced of [false, true]) {
      await page.emulateMedia({ reducedMotion: reduced ? 'reduce' : 'no-preference' });
      await load();
      await page.locator('.step-nav-btn[data-dest="step2"]').click();
      // Pause fixture timers so JavaScript cannot advance the scan to a different step.
      await page.clock.pauseAt(new Date());
      for (const sample of [0, 600, 800]) {
        await capture((reduced ? 'reduced-' : 'motion-') + sample, sample, reduced);
      }
      await page.clock.resume();
    }
  } finally {
    await browser.close();
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
