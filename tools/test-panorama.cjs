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
 assert.equal(await p.inputValue('#service'),'yandex');
 assert.match(await p.innerText('#status'),/test\.invalid/);
 const open=()=>p.click('button[type=submit]');
 await p.selectOption('#service','google');await p.fill('#key','google-test');await open();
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
 // Отдельный сценарий для Mapillary. Заменяем SDK, а запросы снимков
 // проверяем с реальными координатами по обе стороны 180-го меридиана.
 await p.unrouteAll();
 const mapScript=`window.mapillary={Viewer:class{
   async moveTo(id){if(id!=='closest')throw Error('wrong image')}
   getPosition(){return {lat:0,lng:-179.99999}}
   getBearing(){return 75}
   resize(){}
   on(){}
 }}`;
 const hash=require('node:crypto').createHash('sha384').update(mapScript).digest('base64');
 const testPage=html.replace(/script.integrity='sha384-[^']+'/,"script.integrity='sha384-"+hash+"'");
 const boxes=[];
 await p.route('**/*',route=>{
   const u=new URL(route.request().url());
   if(u.hostname==='test.invalid')return route.fulfill({contentType:'text/html',body:testPage});
   if(u.hostname==='cdn.jsdelivr.net'){
     const css=u.pathname.endsWith('.css');
     if(css)return route.abort();
     return route.fulfill({headers:{'Access-Control-Allow-Origin':'*'},contentType:'application/javascript',body:mapScript});
   }
   if(u.hostname!=='graph.mapillary.com')return route.abort();
   assert.equal(route.request().headers().authorization,'OAuth map-test');
   const bbox=u.searchParams.get('bbox').split(',').map(Number);
   boxes.push(bbox);
   const coords=bbox[0]===-180?[-179.99999,0]:[179.9996,0];
   return route.fulfill({headers:{'Access-Control-Allow-Origin':'*'},json:{data:[{
     id:coords[0]<0?'closest':'farther',geometry:{coordinates:coords}
   }]}});
 });
 await p.goto('https://test.invalid/');
 await p.selectOption('#service','mapillary');
 await p.evaluate(()=>movePanorama(0,179.99995));
 await p.fill('#key','map-test');await open();
 await p.waitForFunction(()=>document.querySelector('output').innerText.includes('75°'),null,{timeout:5000});
 assert.equal(boxes.length,2);
 assert.equal(boxes[0][2],180);assert.equal(boxes[1][0],-180);
 assert.deepEqual(errors,[]);
 console.log('OK',req.length);
 } finally {await b.close()}
})();
