// PlanetX Lite. Copyright (C) 2026 ООО «Информ++». SPDX-License-Identifier: Apache-2.0
// Автономная проверка с Playwright. Вместо внешних API отвечают заглушки.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const html=require('fs').readFileSync(require('node:path').join(__dirname,'../crates/ui/src/panorama.html'),'utf8').replace('__LANG__','ru').replace('__LAT__','55.765080').replace('__LON__','37.605450');
(async()=>{
 const b=await chromium.launch({...process.env.CHROME_PATH && {executablePath:process.env.CHROME_PATH},headless:true});
 try {
 const p=await b.newPage();
 const errors=[];p.on('pageerror',err=>errors.push(err.message));
 const req=[];
 await p.route('**/*',route=>{
   const u=new URL(route.request().url());if(u.hostname==='test.invalid')return route.fulfill({contentType:'text/html',body:html});req.push(u);
   let body;
   if(u.hostname==='maps.googleapis.com')body=`
   window.google={maps:{
   StreetViewPreference:{NEAREST:'NEAREST'},
   StreetViewService:class{getPanorama(o,cb){cb({location:{pano:'id'}},o.radius===25?'ZERO_RESULTS':'OK')}},
   StreetViewPanorama:class{getPosition(){return {lat:()=>40.758,lng:()=>-73.9855}}getPov(){return {heading:85}}addListener(){}}
   }};initPano();`;
   else body=`window.ymaps={ready:f=>f(),panorama:{locate:p=>Promise.resolve([p]),Player:class{constructor(el,p){this.p=p;this.events={add(){}}}getPanorama(){return {getPosition:()=>this.p}}getDirection(){return [99,0]}}}}`;
   return route.fulfill({contentType:'application/javascript',body});
 });
 await p.goto('https://test.invalid/');
 const open=()=>p.click('button[type=submit]');
 await p.fill('#key','google-test');await open();
 await p.waitForFunction(()=>document.querySelector('output').innerText.includes('85°'),null,{timeout:4000});
 await p.selectOption('#radius','25');await open();
 await p.waitForFunction(()=>document.querySelector('#status').innerText.includes('нет'),null,{timeout:4000});
 await p.selectOption('#service','yandex');assert.equal(await p.inputValue('#key'),'');
 await p.fill('#key','yandex-test');await open();
 await p.waitForFunction(()=>document.querySelector('output').innerText.includes('99°'),null,{timeout:4000});
 await p.evaluate(()=>movePanorama(59.9359,30.3259));
 await p.waitForFunction(()=>document.querySelector('output').innerText.includes('99°'),null,{timeout:4000});
 assert.match(await p.innerText('output'),/59.935900/);
 await p.click('#forget');assert.equal(await p.inputValue('#key'),'');
 assert.equal(req.length,4);
 for(const u of req)assert.equal(u.searchParams.get('key')||u.searchParams.get('apikey'),u.hostname==='maps.googleapis.com'?'google-test':'yandex-test');
 assert.deepEqual(errors,[]);
 console.log('OK',req.length);
 } finally {await b.close()}
})();
