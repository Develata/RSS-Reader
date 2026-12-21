// The same Reader host lifetime contract in the real same-origin Web app.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const http = require('node:http');
const { chromium } = require('playwright/test');
const { readerControls } = require('./reader_controls_scenarios.cjs');
const { readerHostLifetime } = require('./reader_host_scenarios.cjs');
const { readerShortcutInputs } = require('./reader_shortcut_scenarios.cjs');
const { readerFlagWrites } = require('./reader_write_scenarios.cjs');
const { readerPresentation } = require('./reader_presentation_scenarios.cjs');
const { readerMetadata } = require('./reader_metadata_scenarios.cjs');
const { readerNavigation } = require('./reader_navigation_scenarios.cjs');
const { readerRereadRecovery } = require('./reader_recovery_scenarios.cjs');

(async () => {
  const root = path.resolve(__dirname, '../..');
  const output = path.resolve(process.env.ARTIFACT_DIR || 'target/reader-host-web');
  assert.ok(output.startsWith(path.join(root, 'target') + path.sep));
  await fs.mkdir(output, {recursive:true});
  assert.ok((await fs.realpath(output)).startsWith(await fs.realpath(path.join(root,'target')) + path.sep));
  const workDir = path.join(output, 'server-work');
  assert.equal(await fs.stat(workDir).then(()=>true,()=>false), false, 'use a fresh isolated server work directory');
  const report = {suite:'reader_host',status:'running',checks:[],pageErrors:[],consoleErrors:[],expectedConsoleErrors:[]};
  let browser, harness, images, page;
  try {
    const png = await fs.readFile(path.join(root,'icons/icon.png'));
    images = http.createServer((_request,response)=>response.writeHead(200,{'Content-Type':'image/png'}).end(png));
    await new Promise(resolve=>images.listen(0,'127.0.0.1',resolve));
    const imageURL = `http://127.0.0.1:${images.address().port}/reader.png`;
    const { startHarness } = await import('./server_harness.mjs');
    const suffix = process.platform==='win32' ? '.exe' : '';
    const target = process.env.CARGO_TARGET_DIR || path.join(root,'target');
    harness = await startHarness({
      serverBin:process.env.RSSR_WEB_BIN || path.join(target,'debug/rssr-web'+suffix),
      fixtureBin:process.env.RSSR_FIXTURE_BIN || path.join(target,'debug/examples/browser_fixture_library'+suffix),
      staticDir:path.resolve(root,process.env.PUBLIC_DIR || 'target/dx/rssr-app/release/web/public'),
      seedsDir:path.join(root,'tests/fixtures/browser_state'),themesDir:path.join(root,'assets/themes'),
      workDir,artifactDir:output,port:Number(process.env.RSSR_WORKSPACE_PORT || 8119),username:'smoke',password:'smoke-pass-123',
    });
    const session = await harness.server.useSeed('directory-contract',{edit:({core,entry_content:content,app_state:app})=>{
      core.settings.entries_page_size=8; core.settings.archive_after_months=120;
      app.entries_workspace.show_archived=false;
      for(const entry of content.entries) entry.content_html = '<p>Reader host lifetime fixture.</p>'.repeat(30)
        + `<img src="${imageURL}" alt="Reader host fixture">` + '<p>After the image.</p>'.repeat(15);
    }});
    browser = await chromium.launch({headless:true,...(process.env.CHROME_BIN ? {executablePath:process.env.CHROME_BIN} : {channel:'chrome'})});
    report.browser=browser.version();report.serverBuild=harness.server.buildId;
    const context = await browser.newContext();
    const split=session.cookie.indexOf('=');
    await context.addCookies([{name:session.cookie.slice(0,split),value:session.cookie.slice(split+1),url:harness.server.origin,httpOnly:true,sameSite:'Strict'}]);
    page=await context.newPage();page.setDefaultTimeout(15000);
    page.on('pageerror',e=>report.pageErrors.push(String(e)));
    page.on('console',m=>{if(m.type()==='error')report.consoleErrors.push(m.text());});
    await page.goto(harness.server.origin+'/entries');
    const entries=()=>page.locator('[data-page="entries"][data-position-ready="true"]').waitFor();
    await entries();
    for(const width of [1280,390]) {
      await page.setViewportSize({width,height:844});
      await readerControls({page, entries,
        openReader: () => page.locator('[data-slot="entry-card-title"]').first().click(),
        ready: () => page.locator('[data-page="reader"][data-position-ready="true"]').waitFor(),
        check: async (name, run) => report.checks.push({name: name + '-' + width, width, facts: await run(), pass: true}),
        capture: state => page.screenshot({path: path.join(output, width + '-' + state + '.png')}),
      });
      const facts=await readerHostLifetime({page,
        openReader:()=>page.locator('[data-slot="entry-card-title"]').first().click(),
        ready:()=>page.locator('[data-page="reader"][data-state="loaded"][data-position-ready="true"]').waitFor(),
        entries,
        screenshot:()=>page.screenshot({path:path.join(output,`${width}-cleanup.png`),animations:'disabled'}),
      });
      report.checks.push({name:'navigation-'+width,width,pass:true,facts});
      const shortcuts=await readerShortcutInputs({page,
        openReader:()=>page.locator('[data-slot="entry-card-title"]').nth(3).click(),
        ready:()=>page.locator('[data-page="reader"][data-state="loaded"][data-position-ready="true"]').waitFor(),
        entries,
        screenshot:()=>page.screenshot({path:path.join(output,`${width}-shortcuts.png`),animations:'disabled'}),
      });
      report.checks.push({name:'shortcuts-'+width,width,pass:true,shortcuts});
      const flagWrites=await readerFlagWrites({page,
        openReader:()=>page.locator('[data-slot="entry-card-title"]').nth(3).click(),
        ready:()=>page.locator('[data-page="reader"][data-state="loaded"][data-position-ready="true"]').waitFor(),
        entries,
        storedFlag:async(id,flag)=>(await harness.server.api('GET',`/api/v1/entries/${id}`,session.cookie)).entry[`is_${flag}`],
      });
      report.checks.push({name:'writes-'+width,width,pass:true,flagWrites});
      const errorsBefore = report.consoleErrors.length;
      const recovery=await readerRereadRecovery({page,
        openReader:()=>page.locator('[data-slot="entry-card-title"]').nth(3).click(),
        ready:()=>page.locator('[data-page="reader"][data-state="loaded"][data-position-ready="true"]').waitFor(),
        entries,
        storedFlag:async(id,flag)=>(await harness.server.api('GET',`/api/v1/entries/${id}`,session.cookie)).entry[`is_${flag}`],
        setStoredFlag:async(id,flag,value)=>{
          const {csrf_token}=await harness.server.api('GET','/api/v1/session',session.cookie);
          const response=await context.request.put(`${harness.server.origin}/api/v1/entries/${id}/${flag}`,{
            headers:{Origin:harness.server.origin,'x-rssr-csrf':csrf_token,'x-rssr-build':harness.server.buildId},
            data:{[flag]:value},
          });
          assert.ok(response.ok());await response.json();
        },
      });
      const expectedErrors=report.consoleErrors.slice(errorsBefore);
      assert.deepEqual(expectedErrors,['Failed to load resource: the server responded with a status of 503 (Service Unavailable)']);
      report.expectedConsoleErrors.push(...expectedErrors);
      report.consoleErrors.length=errorsBefore;
      report.checks.push({name:'recovery-'+width,width,pass:true,recovery});
    }
    report.presentation=await readerPresentation({page,server:harness.server,cookie:session.cookie});
    report.navigation=await readerNavigation({page,server:harness.server});
    report.metadata=await readerMetadata({page,server:harness.server,imageURL});
    assert.deepEqual(report.pageErrors,[]);assert.deepEqual(report.consoleErrors,[]);
    report.status='passed';
  } catch(error) {
    report.status='failed';report.error=String(error.stack);process.exitCode=1;
    await page?.screenshot({path:path.join(output,'failure.png')}).catch(()=>{});
  } finally {
    await browser?.close();await harness?.close();
    images?.closeAllConnections();await new Promise(resolve=>images ? images.close(resolve) : resolve());
    await fs.writeFile(path.join(output,'acceptance.json'),JSON.stringify(report,null,2));
    console.log(JSON.stringify(report));
  }
})().catch(error=>{console.error(error);process.exitCode=1;});
