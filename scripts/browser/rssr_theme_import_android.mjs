// Actual Android DocumentsUI + isolated test host. Does not install/reset apps or own adb mappings.
// Requires scripts/android/theme-import/ThemeImportDocuments.kt in the test APK only.
// node scripts/browser/rssr_theme_import_android.mjs --process-file <run>/process.json
//   --artifact-dir <fresh directory under target>
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import {DatabaseSync} from 'node:sqlite';
import {connect,evaluate,waitFor,selectorExists,sleep} from './cdp_session.mjs';
import {pointerClick} from './server_page.mjs';
import {readAndroidTree} from './android_accessibility_tree.cjs';
import {observeImportEvent} from './android_import_event.mjs';
const args=new Map();for(let i=2;i<process.argv.length;i+=2)args.set(process.argv[i],process.argv[i+1]);
const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'../..');
const identity=JSON.parse((await fs.readFile(path.resolve(args.get('--process-file')),'utf8')).replace(/^\uFEFF/,''));
const {serial}=identity,pkg=identity.package,pid=String(identity.pid);
assert.equal(identity.platform,'android');assert.equal(pkg,'io.github.develata.rssreader.backpolicytest');
assert.match(pid,/^\d+$/);assert.match(identity.source,/^[0-9a-f]{40}$/);
const cdp=new URL(identity.cdp);assert.equal(cdp.protocol,'http:');assert.equal(cdp.hostname,'127.0.0.1');
const port=Number(cdp.port);assert.ok(Number.isInteger(port)&&port>=1024&&port<=65535);
const adb=(...args)=>execFileSync('adb',['-s',serial,...args],{windowsHide:true,maxBuffer:40*1024*1024,timeout:30000});
const text=(...args)=>adb(...args).toString('utf8').trim(),sha=b=>createHash('sha256').update(b).digest('hex');
if(identity.lockHelperSha256)assert.equal(text('shell','run-as',pkg,'sha256sum','files/native-back-save-lock').split(/\s/)[0],identity.lockHelperSha256);
const apkHash=sha(await fs.readFile(identity.apk));assert.equal(apkHash,identity.artifactSha256);
const installed=text('shell','pm','path',pkg).match(/^package:(\/data\/app\/[A-Za-z0-9_+~=/.-]+\/base\.apk)$/)?.[1];assert.ok(installed);
assert.equal(text('shell','sha256sum',installed).split(/\s/)[0],apkHash);
assert.equal(text('shell','run-as',pkg,'pwd'),'/data/user/0/'+pkg);assert.equal(text('shell','pidof',pkg),pid);
assert.ok(text('forward','--list').split(/\r?\n/).some(line=>line.trim()===`${serial} tcp:${port} localabstract:webview_devtools_remote_${pid}`));
const output=path.resolve(args.get('--artifact-dir')),relative=path.relative(path.join(root,'target'),output);
assert.ok(relative&&!relative.startsWith('..')&&!path.isAbsolute(relative));await fs.mkdir(output);
const picker=text('shell','cmd','package','resolve-activity','--brief','-a','android.intent.action.OPEN_DOCUMENT','-c','android.intent.category.OPENABLE','-t','text/css').split(/\r?\n/).at(-1);
assert.match(picker,/^com\.(?:google\.)?android\.documentsui\/(?:com\.android\.documentsui)?\.picker\.PickActivity$/);
const pickerPackage=picker.split('/')[0];
const activity=pkg+'/dev.dioxus.main.MainActivity';

const remote='/data/local/tmp/rssr-theme-import-'+pid;adb('shell','mkdir','-p',remote);
const report={suite:'native_files',identity,status:'running',platform:'android',serial,pkg,apkHash,source:identity.source,sourcePatchSha256:identity.sourcePatchSha256,
 checks:[],pageErrors:[],picker,fixture:'test-only DocumentsProvider; actual system picker and ContentResolver; injected read failure/delay',
 scriptSha256:sha(await fs.readFile(new URL(import.meta.url)))};
let client;
const resumed=()=>text('shell','dumpsys','activity','activities').split(/\r?\n/).filter(l=>/^\s*(?:mResumedActivity:|topResumedActivity=)/.test(l));
// Android's activity and window services can print the same class as ".picker.X" or "pkg.picker.X".
const fullComponent = value => value.replace(/([\w.]+)\/\./, '$1/$1.');
const hasComponent = (line, component) => {
 const observed = line?.match(/\bu\d+ ([\w.]+\/[\w.$]+)/)?.[1];
 return Boolean(observed) && fullComponent(observed) === fullComponent(component);
};
const foreground=component=>{const actual=resumed();assert.ok(actual.some(l=>hasComponent(l,component)),'expected foreground '+component+', observed '+actual.join(' / '))};
const waitForeground=async component=>{for(let i=0;i<130;i++){if(resumed().some(l=>hasComponent(l,component)))return;await sleep(100)}foreground(component)};
const nativeInput=(component,...args)=>{foreground(component);adb('shell','input',...args)};
const accessibleNodes = xml => Array.from(xml.matchAll(/<node\b[^>]*>/g), match => match[0]);
const waitForInputWindow = async component => {
 const deadline = Date.now() + 8000;
 let focus;
 do {
  focus = text('shell', 'dumpsys', 'window', 'displays').split(/\r?\n/).find(line => line.includes('mCurrentFocus='));
  if (hasComponent(focus, component)) return;
  await sleep(125);
 } while (Date.now() < deadline);
 throw new Error('expected focused input window ' + component + ', observed ' + focus);
};
let dumpSequence = 0;
const snapshot=async(name,component,requiredNode)=>{
 foreground(component);
 await waitForInputWindow(component);
 // A resumed Activity can expose only the WebView root while DocumentsUI returns input focus.
 let xml;
 for (let attempt = 0; attempt < 3; attempt++) {
  try {
   xml = readAndroidTree(text, remote + '/ui-' + ++dumpSequence + '.xml');
   assert.ok(xml.includes('package="' + component.split('/')[0] + '"'), 'expected the current window in ' + name);
   if (requiredNode) assert.ok(accessibleNodes(xml).some(requiredNode), 'waiting for ' + name + ' in the accessibility tree');
   break;
  } catch (error) {
   (report.snapshotAttempts ??= []).push({name, attempt, error: String(error.stderr || error.message)});
   if (attempt === 2) throw error;
   await sleep(300);
   foreground(component);
  }
 }
 await fs.writeFile(path.join(output, name + '.xml'), xml);
 foreground(component);await fs.writeFile(path.join(output,name+'.png'),adb('exec-out','screencap','-p'));return xml;
};
const boundsOf=(xml,predicate)=>{
 const node = accessibleNodes(xml).find(predicate);
 assert.ok(node, 'expected accessible system control');
 const match = node.match(/bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/);
 assert.ok(match, 'missing bounds of system control');
 const bounds = match.slice(1).map(Number);
 assert.ok(bounds[2] > bounds[0] && bounds[3] > bounds[1], 'empty system control bounds: ' + node);
 return bounds;
};
const tapNode=(xml,predicate,component=picker)=>{
 const [left,top,right,bottom]=boundsOf(xml,predicate);
 nativeInput(component,'tap',String(Math.floor((left+right)/2)),String(Math.floor((top+bottom)/2)));
};
report.homeNavigations = [];
const nativeHome = async name => {
 const attempt = {label:name, trusted:false};
 report.homeNavigations.push(attempt);
 await tapSettingsButton({action:'activate-home',label:'Read / 首页'}, attempt, name, async start => {
  await selectorExists(client, '[data-page="entries"]');
  attempt.entriesObservedMs = Math.round(performance.now() - start);
 });
};
const click=async selector=>{await evaluate(client,`document.querySelector(${JSON.stringify(selector)}).scrollIntoView({block:'center',behavior:'instant'})`);await sleep(100);await pointerClick(client,selector)};
const status=()=>evaluate(client,`document.querySelector('[data-layout="settings-save-region"]')?.innerText||''`);
const form=()=>evaluate(client,`({draft:document.querySelector('#settings-custom-css')?.value,preview:getComputedStyle(document.documentElement).getPropertyValue('--rssr-import-test').trim(),status:document.querySelector('[data-layout="settings-save-region"]')?.innerText})`);
const setCss=async raw=>{await evaluate(client,`(()=>{const e=document.querySelector('#settings-custom-css');e.value=${JSON.stringify(raw)};e.dispatchEvent(new Event('input',{bubbles:true}));})()`);await sleep(150)};
report.pickerLaunches = [];
const importButton = {action:'import-custom-css-file', label:'导入主题文件'};
const previewButton = {action:'apply-custom-css', label:'预览当前 CSS'};
const tapSettingsButton = async ({action,label}, attempt, snapshotName, verify) => {
 await waitForInputWindow(activity);
 const selector=JSON.stringify(`[data-action="${action}"]`);
 await evaluate(client, `(() => {
   const button=document.querySelector(${selector});
   if (!button || button.disabled) throw Error('Expected an enabled settings button: ${action}');
   if ('${action}' !== 'activate-home') button.scrollIntoView({block:'center',behavior:'instant'});
 })()`);
 const button = node => node.includes('class="android.widget.Button"') &&
   (node.includes(`text="${label}"`) || node.includes(`content-desc="${label}"`));
 const xml = await snapshot(snapshotName, activity, button);
 attempt.bounds = boundsOf(xml, button);
 const [left, top, right, bottom] = attempt.bounds;
 const [originX, originY] = boundsOf(xml, node => node.includes('class="android.webkit.WebView"'));
 // Convert the exact integer system tap, not the ideal DOM center, to viewport coordinates.
 const x = Math.floor((left + right) / 2) - originX;
 const y = Math.floor((top + bottom) / 2) - originY;
 // A tree dump takes time. Recheck the live window and the hit target just
 // before sending the one OS tap. A capture listener alone does not prove
 // delivery to Dioxus or the expected effect of the action.
 const element = await waitFor(client, `(() => {
   const target = document.querySelector(${selector});
   if (!target || !target.dataset.dioxusId || target.disabled || !document.hasFocus() || document.hidden) return false;
   const point = [${x} / devicePixelRatio, ${y} / devicePixelRatio];
   if (!target.contains(document.elementFromPoint(...point))) return false;
   window.__themeActivated = false;
   target.addEventListener('click', e => {window.__themeActivated=e.isTrusted}, {once:true,capture:true});
   return {id: target.dataset.dioxusId, point};
 })()`, 5000);
 await waitForInputWindow(activity);
 assert.equal(text('shell','pidof',pkg),pid);
 attempt.hit = element.point;
 attempt.focused = true;
 const finish = observeImportEvent(client, Number(element.id));
 const start = performance.now();
 try {
  tapNode(xml, button, activity);
  await waitFor(client, 'window.__themeActivated === true', 5000);
  attempt.trusted = true;
  attempt.clickObservedMs = Math.round(performance.now() - start);
  await verify(start);
 } catch (error) {
  // Preserve the first failure. Sample the import UI and window without repeating the tap.
  attempt.failedMs = Math.round(performance.now() - start);
  try { attempt.foreground = resumed(); } catch {}
  try {
   attempt.focus = text('shell', 'dumpsys', 'window', 'displays').split(/\r?\n/).find(l => l.includes('mCurrentFocus='));
  } catch {}
  try {
   const {draft, status} = await form();
   attempt.draftLength = draft?.length;
   attempt.feedback = status?.slice(0, 180);
  } catch {}
  throw error;
 } finally {
  attempt.eventStatus = finish();
  console.log('B07 ' + action, JSON.stringify(attempt));
 }
 assert.deepEqual(attempt.eventStatus, [200], 'one acknowledged Dioxus click for ' + attempt.label);
};
const open = async label => {
 const attempt = {label, trusted: false, pickerResumed: false};
 report.pickerLaunches.push(attempt);
 await tapSettingsButton(importButton, attempt, 'import-trigger-' + report.pickerLaunches.length, async start => {
  await waitForeground(picker);
  attempt.pickerResumed = true;
  attempt.pickerObservedMs = Math.round(performance.now() - start);
  await waitForInputWindow(picker);
 });
};
const choose=async(name,label)=>{
 await open(label);let xml=await snapshot(label+'-picker',picker);
 if(!xml.includes(`text="${name}.css"`)){
  tapNode(xml,n=>/content-desc="(?:显示根目录|显示根目录列表|Show roots|打开导航抽屉|Open navigation drawer)"/.test(n));
  await sleep(250);xml=await snapshot(label+'-roots',picker);
  tapNode(xml,n=>n.includes('text="RSSR theme import test"'));await sleep(250);
  xml=await snapshot(label+'-documents',picker);
 }
 // DocumentsUI may remember its large grid layout, where the last fixture is off-screen.
 if(xml.includes('resource-id="'+pickerPackage+':id/sub_menu_list"')){
  tapNode(xml,n=>n.includes('resource-id="'+pickerPackage+':id/sub_menu_list"'));
  await sleep(200);xml=await snapshot(label+'-list',picker);
 }
 assert.ok(xml.includes('package="'+pickerPackage+'"'));
 tapNode(xml,n=>n.includes(`text="${name}.css"`));await waitForeground(activity);
};
const stored=async name=>{
 if(identity.lockHelperSha256){
  // Read the committed value in SQLite on the device. A live DB/WAL file copy can span two transactions.
  const value=JSON.parse(text('shell','run-as',pkg,'files/native-back-save-lock','--read-settings'));
  await fs.writeFile(path.join(output,name+'.json'),JSON.stringify(value,null,2));
  return value;
 }
 // Older standalone process manifests provide only the DocumentsProvider fixture.
 const dir=path.join(output,name);await fs.mkdir(dir);
 const archive=path.join(output,name+'.tar');await fs.writeFile(archive,adb('exec-out','run-as',pkg,'tar','cf','-','files/RSS-Reader'));
 execFileSync('tar',['-xf',archive,'-C',dir]);
 const db=new DatabaseSync(path.join(dir,'files/RSS-Reader/library.sqlite3'),{readOnly:true});
 assert.equal(db.prepare('SELECT COUNT(*) n FROM entries').get().n,100);assert.equal(db.prepare('SELECT COUNT(*) n FROM feeds').get().n,6);
 assert.ok(db.prepare('SELECT url FROM feeds').all().every(f=>new URL(f.url).hostname==='127.0.0.1'));
 const value=JSON.parse(db.prepare("SELECT value FROM app_settings WHERE key='user_settings'").get().value);db.close();return value;
};
const advanced=async()=>{if(!await evaluate(client,`document.querySelector('[data-layout="theme-advanced"]').open`))await click('[data-slot="theme-advanced-toggle"]')};
const pending=async()=>{for(let i=0;i<100;i++){try{if(text('shell','run-as',pkg,'cat','files/theme-import-fixture/opened')==='delayed')return}catch{}await sleep(100)}throw Error('provider did not open delayed stream')};
const resetDelay=()=>{adb('shell','run-as',pkg,'mkdir','-p','files/theme-import-fixture');adb('shell','run-as',pkg,'rm','-f','files/theme-import-fixture/release','files/theme-import-fixture/opened')};
const release=()=>adb('shell','run-as',pkg,'touch','files/theme-import-fixture/release');
const check=async(name,run)=>{try{await run();report.checks.push({name,pass:true});console.log('PASS '+name)}catch(error){report.checks.push({name,pass:false,error:String(error.stack)});throw error}};
try{
 let target;for(let i=0;i<100&&!target;i++){try{target=(await(await fetch(cdp+'json/list',{signal:AbortSignal.timeout(1000)})).json()).find(t=>t.type==='page'&&/dioxus/.test(t.url))}catch{}if(!target)await sleep(100)}
 assert.ok(target);client=connect(target.webSocketDebuggerUrl);client.on('Runtime.exceptionThrown',e=>report.pageErrors.push(e.exceptionDetails));
 await client.send('Runtime.enable');await client.send('Page.enable');report.webViewVersion=(await client.send('Browser.getVersion')).product;
 await client.send('Network.enable');
 report.viewportWidths=[await evaluate(client,'innerWidth')];
 report.androidVersion=text('shell','getprop','ro.build.version.release');report.sdk=text('shell','getprop','ro.build.version.sdk');
 await selectorExists(client,'[data-page="entries"][data-position-ready="true"]',20000);
 await click('[data-nav="settings"]');await selectorExists(client,'#settings-theme-mode');await advanced();
 const original=await stored('initial-db');
 const valid='\uFEFF/* Android 导入 */\r\n:root { --rssr-import-test: 37; }\r\n';
 const displayedValid=valid.replaceAll('\r\n','\n'); // HTML textarea normalizes line endings; SQLite must retain the imported bytes.
 if(args.has('--bom-mode')){
  assert.ok(['baseline','fixed'].includes(args.get('--bom-mode')));report.bomCases=[];
  await check('leading-bom-render-'+args.get('--bom-mode'),async()=>{
   for(const raw of [displayedValid.slice(1),displayedValid]){
    await setCss(raw);await click('[data-action="apply-custom-css"]');await sleep(300);
    const actual=await evaluate(client,`({draft:document.querySelector('#settings-custom-css').value,style:document.querySelector('#user-custom-css').textContent,rules:Array.from(document.querySelector('#user-custom-css').sheet.cssRules,r=>r.cssText),preview:getComputedStyle(document.documentElement).getPropertyValue('--rssr-import-test').trim()})`);
    report.bomCases.push(actual);assert.equal(actual.draft,raw);
    assert.equal(actual.style,args.get('--bom-mode')==='fixed'?raw.replace(/^\uFEFF/,''):raw);
    assert.equal(actual.preview,raw.startsWith('\uFEFF')&&args.get('--bom-mode')==='baseline'?'':'37');
   }
   assert.deepEqual(await stored('bom-preview-db'),original);await snapshot('bom-'+args.get('--bom-mode'),activity);
  });
 }else{
 await check('system-picker-cancel-preserves-draft-preview-and-storage',async()=>{
  const before=await form();await open('cancel');await snapshot('cancel-picker',picker);nativeInput(picker,'keyevent','4');await waitForeground(activity);
  await waitFor(client,`document.body.innerText.includes('已取消载入 CSS 文件')`);
  const after=await form();assert.equal(after.draft,before.draft);assert.equal(after.preview,before.preview);assert.deepEqual(await stored('cancel-db'),original);
 });
 await check('utf8-bom-crlf-import-previews-exact-text-without-saving',async()=>{
  await choose('valid','valid');await waitFor(client,`document.querySelector('#settings-custom-css').value===${JSON.stringify(displayedValid)}`);
  await waitFor(client,`getComputedStyle(document.documentElement).getPropertyValue('--rssr-import-test').trim()==='37'`);
  assert.equal((await form()).preview,'37');assert.match(await status(),/尚未保存/);assert.deepEqual(await stored('preview-db'),original);
  await snapshot('valid-preview',activity);
 });
 for(const [name,message] of [['invalid-utf8','不是有效 UTF-8'],['oversize','不能超过 65536 字节'],['invalid-css','自定义 CSS 格式无效'],['read-failure','RSSR injected provider read failure']]){
  await check(name+'-keeps-current-draft-preview-and-storage',async()=>{
   const before=await form();await choose(name,name);await waitFor(client,`document.body.innerText.includes(${JSON.stringify(message)})`);
   const after=await form();assert.equal(after.draft,before.draft);assert.equal(after.preview,before.preview);assert.deepEqual(await stored(name+'-db'),original);
  });
 }
 await check('exact-65536-byte-file-is-admitted',async()=>{
  await choose('boundary','boundary');await waitFor(client,`document.querySelector('#settings-custom-css').value.length===65536`);
  await waitFor(client,`getComputedStyle(document.documentElement).getPropertyValue('--rssr-import-test').trim()===''`);
  const boundary = await form();
  assert.equal(boundary.draft, '/*' + 'x'.repeat(65532) + '*/');
  assert.equal(boundary.preview, '');
  assert.match(boundary.status,/已从文件载入并预览/);assert.deepEqual(await stored('boundary-db'),original);
 });
 await check('later-edit-rejects-delayed-file-and-feedback',async()=>{
  resetDelay();await choose('delayed','delayed-edit');await pending();await setCss('/* later edit */');const before=await form();release();await sleep(700);
  assert.equal(before.draft, '/* later edit */');
  assert.equal(before.preview, '');
  assert.deepEqual(await form(),before);assert.deepEqual(await stored('delayed-edit-db'),original);
 });
 await check('duplicate-import-keeps-first-selection',async()=>{
  const draft=':root { --rssr-import-test: 19; }';
  await setCss(draft);
  const preview=report.previewClick={label:'preview-before-repeat',trusted:false};
  await tapSettingsButton(previewButton,preview,'preview-before-repeat',async()=>{
   await waitFor(client,`getComputedStyle(document.documentElement).getPropertyValue('--rssr-import-test').trim()==='19'`);
  });
  const before=await form();
  assert.equal(before.draft,draft);
  assert.doesNotMatch(before.status,/已有主题文件正在载入/);
  resetDelay();
  await choose('delayed','delayed-duplicate');
  await pending();
  const repeat=report.duplicateImport={label:'repeat-while-reading',trusted:false};
  await tapSettingsButton(importButton,repeat,'repeat-pending-import',async()=>{
   await waitFor(client,`document.querySelector('[data-layout="settings-save-region"]').innerText.includes('已有主题文件正在载入')`,5000);
   foreground(activity);
   await waitForInputWindow(activity);
   const held=await form();
   assert.equal(held.draft,before.draft);
   assert.equal(held.preview,before.preview);
   repeat.busy=held.status.includes('已有主题文件正在载入');
   repeat.pendingPreview=held.preview;
  });
  release();
  await waitFor(client,`document.querySelector('#settings-custom-css').value===${JSON.stringify(displayedValid)}`,10000);
  await waitFor(client,`getComputedStyle(document.documentElement).getPropertyValue('--rssr-import-test').trim()==='37'`);
  const after=await form();
  assert.equal(after.draft,displayedValid);
  assert.equal(after.preview,'37');
  assert.match(after.status,/已从文件载入并预览.*尚未保存/);
  assert.doesNotMatch(after.status,/已有主题文件正在载入/);
  assert.deepEqual(await stored('duplicate-db'),original);
  repeat.importedPreview=after.preview;
  repeat.draftMatchesFirst=after.draft===displayedValid;
 });
 await check('page-disposal-releases-waiter-and-old-provider-cannot-revive',async()=>{
  resetDelay();await choose('delayed','delayed-leave');await pending();await nativeHome('leave-pending-import');
  await click('[data-nav="settings"]');await selectorExists(client,'#settings-theme-mode');await advanced();
  // Physical provider still owns the old read. New caller must fail without stealing it.
  await click('[data-action="import-custom-css-file"]');await waitFor(client,`document.body.innerText.includes('已有主题文件正在载入')`);
  const before=await form();release();await sleep(700);assert.deepEqual(await form(),before);
  await choose('valid','retry-after-disposal');await waitFor(client,`document.querySelector('#settings-custom-css').value===${JSON.stringify(displayedValid)}`);
  assert.equal((await form()).preview,'37');assert.deepEqual(await stored('retry-db'),original);
 });
 await check('explicit-save-persists-only-current-import-and-reopens',async()=>{
  await evaluate(client,`(() => {
    const save=document.querySelector('[data-action="save-settings"]');
    if(!save || save.disabled)throw Error('Save must be enabled for the imported draft');
    save.scrollIntoView({block:'center',behavior:'instant'});
    save.addEventListener('click',e=>{window.__nativeSaveClick=e.isTrusted},{once:true,capture:true});
  })()`);
  const saveButton=n=>n.includes('class="android.widget.Button"') && /(?:text|content-desc)="保存设置"/.test(n);
  const saveTree=await snapshot('before-explicit-save',activity,saveButton);
  const bounds=boundsOf(saveTree,saveButton);
  const displays=text('shell','dumpsys','window','displays');
  const bars={};
  for(const m of displays.matchAll(/InsetsSource id=\w+ type=(navigationBars|statusBars) frame=\[(\d+),(\d+)\]\[(\d+),(\d+)\] visible=true/g)){
   bars[m[1]]=m.slice(2).map(Number);
  }
  report.saveHit = {bounds, bars};
  if (Number(report.sdk) === 35) assert.ok(bars.navigationBars, 'API 35 must expose the visible system navigation bar');
  const [left, top, right, bottom] = bounds;
  for (const [name, [barLeft, barTop, barRight, barBottom]] of Object.entries(bars)) {
   const outside = right <= barLeft || left >= barRight || bottom <= barTop || top >= barBottom;
   assert.ok(outside, 'save bounds intersect ' + name + ': ' + JSON.stringify(report.saveHit));
  }
  tapNode(saveTree,saveButton,activity);
  await waitFor(client,'window.__nativeSaveClick === true',5000);
  await waitFor(client,`document.querySelector('[data-layout="settings-save-region"]').dataset.state==='clean'`,10000);
  assert.match(await status(),/设置已保存/);
  assert.deepEqual(await stored('saved-db'),{...original,custom_css:valid});
  await nativeHome('leave-saved-settings');await click('[data-nav="settings"]');await selectorExists(client,'#settings-theme-mode');await advanced();
  await waitFor(client,`document.querySelector('#settings-custom-css').value===${JSON.stringify(displayedValid)}`);assert.equal((await form()).preview,'37');await snapshot('saved-reopened',activity);
 });
 }
 assert.deepEqual(report.pageErrors,[]);report.status='pass';
}catch(error){report.status='fail';report.error=String(error.stack);process.exitCode=1;
 if(client)try{report.lastPage=await evaluate(client,'document.body.innerText')}catch{}
 if(client)try{report.themeDebug=await evaluate(client,`({draft:document.querySelector('#settings-custom-css')?.value,style:document.querySelector('#user-custom-css')?.textContent,rules:Array.from(document.querySelector('#user-custom-css')?.sheet?.cssRules||[],r=>r.cssText),preview:getComputedStyle(document.documentElement).getPropertyValue('--rssr-import-test')})`)}catch{}
}finally{
 // Only this test provider's gate; never touch documents selected from another provider.
 if(!args.has('--bom-mode'))try{release()}catch{}
 try{
  const state=text('shell','dumpsys','activity','activities');
  const top=state.split(/\* Hist\s+#\d+:/)[1]?.split(/\* Hist\s+#\d+:/)[0]||'';
  if(resumed().some(l=>l.includes(picker))&&top.includes('launchedFromPackage='+pkg+' ')){
   nativeInput(picker,'keyevent','4');await waitForeground(activity);report.cancelledOwnedPickerOnExit=true;
  }
 }catch(error){report.pickerCleanupError=String(error.message)}
 client?.close();
 try{await fs.writeFile(path.join(output,'app.log'),adb('logcat','-d','--pid='+pid,'-v','brief'))}catch(error){report.logCaptureError=String(error.message)}
 await fs.writeFile(path.join(output,'acceptance.json'),JSON.stringify(report,null,2));
}
