// Real system input in the ephemeral emulator. CDP observes the same foreground WebView.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {chromium, expect} = require('playwright/test');

async function main() {
  const [, processFile, , output] = process.argv.slice(2);
  const identity = JSON.parse(await fs.readFile(processFile));
  assert.equal(identity.platform, 'android');
  assert.equal(identity.package, 'io.github.develata.rssreader.backpolicytest');
  const adb = (...args) => execFileSync('adb', ['-s',identity.serial,...args], {encoding:'utf8',timeout:25000}).trim();
  const shell = (...args) => adb('shell', ...args);
  const setting = (group, key, value) => value === 'null' ? shell('settings','delete',group,key) : shell('settings','put',group,key,value);
  const input = (...keys) => {
    assert.ok(shell('dumpsys','activity','activities').split('\n').some(line => /(?:mResumedActivity|topResumedActivity)/.test(line) && line.includes(identity.package+'/')));
    shell('input',...keys.map(String));
  };
  const imeShown = () => /(?:mInputShown|inputShown|isInputViewShown)\s*=\s*true\b/.test(shell('dumpsys','input_method'));
  const xml = (windows=false) => { shell('uiautomator','dump',...(windows?['--windows']:[]),'--compressed','/data/local/tmp/rssr-input-ui.xml'); return adb('exec-out','cat','/data/local/tmp/rssr-input-ui.xml'); };
  const bounds = node => {
    const match=/bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/.exec(node||'');
    assert.ok(match,'expected an accessible system node with screen bounds');
    return match.slice(1).map(Number);
  };
  assert.equal(shell('pidof','-s',identity.package),String(identity.pid));
  const browser = await chromium.connectOverCDP(identity.cdp, {noDefaults: true});
  const page = browser.contexts()[0].pages().find(p => p.url().includes('dioxus'));
  const report = {suite:'native_input',identity,viewportWidths:[await page.evaluate(()=>innerWidth)],checks:[],status:'failed',pageErrors:[]};
  const oldIme=shell('settings','get','secure','show_ime_with_hard_keyboard');
  const oldScale=shell('settings','get','system','font_scale');
  const search=page.locator('[data-field="entry-search"]');
  const title=page.locator('[data-slot="entry-card-title"]').first();
  await fs.mkdir(output,{recursive:true});
  const record = async (name, action) => {
    try { await action(); report.checks.push({name,pass:true}); }
    catch (error) { report.checks.push({name,pass:false,error:String(error.stack)}); throw error; }
  };
  try {
    page.on('pageerror',err=>report.pageErrors.push(String(err)));
    await record('system-keyboard-back-keeps-search',async()=>{
      setting('secure','show_ime_with_hard_keyboard','1');
      await page.locator('[data-action="toggle-search"]').click();
      await search.tap({timeout:1000}).catch(()=>search.click());
      await expect.poll(imeShown,{timeout:10000}).toBe(true);
      input('text','baseline');
      await expect(search).toHaveValue('baseline');
      input('keyevent','4');
      await expect.poll(imeShown).toBe(false);
      await expect(search).toHaveValue('baseline');
      await expect(page.locator('[data-page="entries"]')).toBeVisible();
      await expect(page.locator('[data-layout="exit-hint"]')).toHaveCount(0);
      await search.fill('');
      await search.press('Enter');
    });
    await record('long-press-copy-and-paste',async()=>{
      await title.click();
      const body=page.locator('[data-slot="reader-body-html"]');
      await expect(body).toBeVisible();
      await expect(page.locator('[data-page="reader"][data-position-ready="true"]')).toBeVisible();
      const word=await body.evaluate(async el=>{
        const walker=document.createTreeWalker(el,NodeFilter.SHOW_TEXT);
        while(walker.nextNode()){
          const n=walker.currentNode, offset=n.textContent.indexOf('Reading baseline preserves');
          if(offset<0)continue;
          n.parentElement.scrollIntoView({block:'center'});
          await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)));
          const range=document.createRange(); range.setStart(n,offset+2);range.setEnd(n,offset+3);
          const r=range.getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2,width:innerWidth};
        }
        throw Error('fixture word missing');
      });
      const nodes=xml().match(/<node\b[^>]+>/g)||[];
      const view=bounds(nodes.find(n=>n.includes('class="android.webkit.WebView"')));
      const scale=(view[2]-view[0])/word.width;
      const x=Math.round(view[0]+word.x*scale), y=Math.round(view[1]+word.y*scale);
      // Edge-to-edge WebViews may report clipped accessibility bounds. Calibrate one OS touch.
      await page.evaluate(()=>document.addEventListener('pointerdown',e=>{window.__rssrInputPoint={x:e.clientX,y:e.clientY};},{capture:true,once:true}));
      input('tap',x,y);
      await page.waitForFunction(()=>window.__rssrInputPoint);
      const observed=await page.evaluate(()=>window.__rssrInputPoint);
      const tx=x+Math.round((word.x-observed.x)*scale), ty=y+Math.round((word.y-observed.y)*scale);
      report.touch={word,view,observed,tx,ty};
      input('swipe',tx,ty,tx,ty,950);
      await expect.poll(()=>page.evaluate(()=>getSelection().toString().trim())).toMatch(/Reading/i);
      const selected=await page.evaluate(()=>getSelection().toString());
      const menu=xml(true);
      await fs.writeFile(path.join(output,'selection.xml'),menu);
      const copy=bounds((menu.match(/<node\b[^>]+>/g)||[]).find(n=>/(?:text|content-desc)="(?:Copy|COPY|复制)"/.test(n)));
      input('tap',Math.floor((copy[0]+copy[2])/2),Math.floor((copy[1]+copy[3])/2));
      await page.locator('[data-nav="back"]').click();
      if (!await search.isVisible()) await page.locator('[data-action="toggle-search"]').click();
      await search.click();
      input('keyevent','279'); // KEYCODE_PASTE, delivered by Android to its focused editor.
      await expect(search).toHaveValue(selected);
      await search.fill('');await search.press('Enter');
      if (imeShown()) input('keyevent','4');
    });
    await record('system-font-scale-and-action-hit-test',async()=>{
      const glyph=()=>title.evaluate(el=>{const r=document.createRange();r.selectNodeContents(el);return r.getClientRects()[0].height;});
      const before=await glyph();
      setting('system','font_scale','2.0');
      await expect.poll(()=>Number(shell('settings','get','system','font_scale'))).toBe(2);
      await expect.poll(glyph,{timeout:15000}).toBeGreaterThan(before*1.25);
      report.fontHeights={before,after:await glyph()};
      await title.click();
      const button=page.locator('[data-layout="reader-bottom-bar"] [data-action="toggle-starred"]');
      await expect(button).toBeVisible();
      assert.ok(await button.evaluate(el=>{const r=el.getBoundingClientRect();return r.width>=44&&r.height>=44&&el.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2));}));
      const previous=await button.getAttribute('data-state');
      await button.click();await expect(button).not.toHaveAttribute('data-state',previous);
    });
    assert.deepEqual(report.pageErrors,[]);report.status='passed';
  } finally {
    try { setting('system','font_scale',oldScale);setting('secure','show_ime_with_hard_keyboard',oldIme); }
    finally { await fs.writeFile(path.join(output,'acceptance.json'),JSON.stringify(report,null,2));await browser.close(); }
  }
}
main().catch(e=>{console.error(e);process.exitCode=1;});
