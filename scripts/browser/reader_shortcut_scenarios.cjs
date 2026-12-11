// Observe synchronous host behavior on the real Reader. Synthetic KeyboardEvents
// exercise exclusion facts and key aliases; they do not represent physical IME input.
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');

const paragraphSelector = '[data-layout="reader-body"] p';

async function captureNextParagraph(page) {
  await page.evaluate(selector => {
    delete window.__shortcutParagraph;
    window.addEventListener('keydown', event => {
      const nodes = [...document.querySelectorAll(selector)];
      const index = nodes.findIndex(node => node.textContent.trim() && node.getBoundingClientRect().bottom > 120);
      const node = nodes[index];
      window.__shortcutParagraph = {
        key: event.key, trusted: event.isTrusted, index, text: node?.textContent,
        top: node?.getBoundingClientRect().top, y: scrollY, viewport: innerHeight
      };
    }, {once: true, capture: true});
  }, paragraphSelector);
}

async function expectParagraphReturn(page, before, observation, tolerance = 3) {
  assert.ok(before.index >= 0 && before.top < before.viewport, 'a readable paragraph was visible at the key');
  const paragraph = page.locator(paragraphSelector).nth(before.index);
  await expect(paragraph).toHaveText(before.text);
  await expect.poll(async () => {
    const after = await paragraph.evaluate(node => ({top: node.getBoundingClientRect().top, y: scrollY}));
    observation.after = after;
    observation.documentShift = (after.y + after.top) - (before.y + before.top);
    return Math.abs(after.top - before.top);
  }, {message: 'return restores the same paragraph at its original viewport offset'}).toBeLessThanOrEqual(tolerance);
}

exports.readerShortcutInputs = async ({page, openReader, ready, entries, screenshot}) => {
  await openReader(); await ready();
  await page.locator('[data-slot="reader-title"]').click();
  const origin = await page.locator('[data-page="reader"]').getAttribute('data-position-key');
  await page.evaluate(() => {
    const query = Element.prototype.querySelectorAll;
    let scans = 0;
    const wrapped = function(selector) {
      if (this.matches('[data-page="reader"]') && String(selector).startsWith('[data-layout="reader-body"] p')) scans++;
      return query.call(this,selector);
    };
    Element.prototype.querySelectorAll = wrapped;
    window.__readerShortcutProbe = {
      dispatch(key, facts = {}, target = document.querySelector('[data-page="reader"]'), blocked = false, stop = false) {
        const event = new KeyboardEvent('keydown',{key,bubbles:true,cancelable:true,...facts});
        if (blocked) event.preventDefault();
        scans=0; let atTarget=0;
        target.addEventListener('keydown',e=>{atTarget=scans;if(stop)e.stopPropagation();},{once:true});
        // Capture the raw diagnostic coordinate in the same turn as the input.
        const positionY=scrollY;
        target.dispatchEvent(event);
        return {key,prevented:event.defaultPrevented,scans,atTarget,positionY};
      },
      restore() {
        if (Element.prototype.querySelectorAll!==wrapped) throw Error('Shortcut probe ownership changed');
        Element.prototype.querySelectorAll=query;delete window.__readerShortcutProbe;
      },
    };
  });
  const result={excluded:[],accepted:[]};
  try {
    result.excluded=await page.evaluate(() => {
      const probe=window.__readerShortcutProbe, rows=[];
      const keys=['ArrowLeft','ArrowRight','j','k','m','f'];
      for (const key of keys) {
        for (const field of ['repeat','isComposing','altKey','ctrlKey','metaKey','shiftKey']) {
          rows.push({case:field,...probe.dispatch(key,{[field]:true}),expectedScans:0,expectedPrevented:false});
        }
        const captures=['ArrowLeft','ArrowRight','j','k'].includes(key);
        rows.push({case:'already prevented',...probe.dispatch(key,{},undefined,true),expectedScans:captures?1:0,expectedPrevented:true});
        rows.push({case:'stopped at target',...probe.dispatch(key,{},undefined,false,true),expectedScans:captures?1:0,expectedPrevented:false});
      }
      for (const tag of ['input','textarea','select','editable','nested-editable','editable-false']) {
        const container=document.createElement(tag.includes('editable')?'div':tag);
        if(tag.includes('editable'))container.contentEditable=tag==='editable-false'?'false':'true';
        document.body.append(container);
        const target=tag==='nested-editable'?container.appendChild(document.createElement('span')):container;
        // Editable targets must reject an otherwise unhandled key. Pre-cancel
        // only the noneditable control case, which checks capture without leaving.
        const blocked=tag==='editable-false';
        for(const key of ['j','m']) rows.push({case:tag,...probe.dispatch(key,{},target,blocked),
          expectedScans:blocked&&key==='j'?1:0,expectedPrevented:blocked});
        container.remove();
      }
      const dialog=document.body.appendChild(document.createElement('dialog'));dialog.showModal();
      for(const key of keys)rows.push({case:'dialog',...probe.dispatch(key),expectedScans:0,expectedPrevented:false});
      dialog.close();dialog.remove();
      for(const key of ['r','ｍ','Enter','Escape'])rows.push({case:'unbound',...probe.dispatch(key),expectedScans:0,expectedPrevented:false});
      return rows;
    });
    for(const row of result.excluded) {
      assert.equal(row.scans,row.expectedScans,JSON.stringify(row));
      assert.equal(row.atTarget,row.expectedScans,'capture must precede target: '+JSON.stringify(row));
      assert.equal(row.prevented,row.expectedPrevented,JSON.stringify(row));
    }
    await expect(page.locator('[data-page="reader"]')).toHaveAttribute('data-position-key',origin);
    for(const [key,nav,command] of [
      ['ArrowLeft','previous-unread-entry'],['k','previous-unread-entry'],['K','previous-unread-entry'],
      ['ArrowRight','next-unread-entry'],['j','next-unread-entry'],['J','next-unread-entry'],
      ['m',null,'mark-read'],['M',null,'mark-read'],['f',null,'toggle-starred'],['F',null,'toggle-starred'],
    ]) {
      await page.evaluate(()=>scrollTo(0,600));
      const button=page.locator(command?`[data-layout="reader-bottom-bar"] [data-action="${command}"]`:`[data-nav="${nav}"]`);
      const enabled=await button.isEnabled(), before=await button.getAttribute('data-state');
      if (nav && enabled) await captureNextParagraph(page);
      const row=await page.evaluate(key=>window.__readerShortcutProbe.dispatch(key),key);
      assert.equal(row.prevented,true,'default must be blocked before dispatch returns: '+key);
      assert.equal(row.scans,nav?1:0,key);assert.equal(row.atTarget,nav?1:0,key);
      if(nav&&enabled) {
        row.before = await page.evaluate(() => window.__shortcutParagraph);
        assert.equal(row.before.key, key);
        assert.equal(row.before.y, row.positionY);
        await expect(page.locator('[data-page="reader"]')).not.toHaveAttribute('data-position-key',origin);await ready();
        await page.locator('[data-nav="back"]').click();await ready();
        await expect(page.locator('[data-page="reader"]')).toHaveAttribute('data-position-key',origin);
        await expectParagraphReturn(page, row.before, row, 0.5);
        row.restoredY = row.after.y;
      } else if(command) {
        await expect(button).not.toHaveAttribute('data-state',before);
        await page.evaluate(key=>window.__readerShortcutProbe.dispatch(key),key);
        await expect(button).toHaveAttribute('data-state',before);
      }
      result.accepted.push({...row,navigated:!!nav&&enabled});
    }
    await screenshot();
    await page.locator('[data-nav="back"]').click();await entries();
    const outside=await page.evaluate(()=>window.__readerShortcutProbe.dispatch('j',{},document.body));
    assert.equal(outside.scans,0);assert.equal(outside.prevented,false);
    result.outside=outside;
    return result;
  } finally {
    await page.evaluate(()=>window.__readerShortcutProbe.restore());
  }
};

/** Measure the paragraph the reader sees, including a return with different content height above it. */
exports.readerShortcutReturn = async ({page, key, entry, ready, observation}) => {
  const reader = page.locator('[data-page="reader"]');
  await expect(page.locator('[data-nav="next-unread-entry"]')).toBeEnabled();
  // A plain title click cancels an earlier restoration without starting a wheel animation.
  await reader.locator('[data-slot="reader-title"]').click();
  await page.evaluate(() => scrollTo({top: 900, behavior: 'instant'}));
  await expect.poll(() => page.evaluate(() => Math.abs(scrollY - 900))).toBeLessThanOrEqual(3);
  await captureNextParagraph(page);
  await page.keyboard.press(key);
  const before = await page.evaluate(() => window.__shortcutParagraph);
  Object.assign(observation, {atKey: before.y, before});
  assert.equal(before.key, key);
  assert.ok(before.trusted && before.y >= 600, 'trusted shortcut in a scrolled article');
  await expect(reader).not.toHaveAttribute('data-position-key', entry);
  await ready();

  // This branch must restore the same text even when raw document scrollY would move it.
  const reflow = key === 'ArrowRight' ? await page.addStyleTag({content:
    '[data-position-key=' + JSON.stringify(entry) + '] [data-layout="reader-body"]::before {content:"";display:block;height:96px}'
  }) : null;
  try {
    await page.locator('[data-nav="back"]').click();
    await expect(reader).toHaveAttribute('data-position-key', entry);
    await ready();
    await expectParagraphReturn(page, before, observation);
    if (reflow) assert.ok(observation.documentShift >= 32, 'controlled reflow must change the paragraph document position');
  } finally {
    if (reflow) await reflow.evaluate(node => node.remove());
  }
};
