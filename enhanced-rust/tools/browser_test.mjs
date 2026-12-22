// End-to-end test of the compiled site in a real, visible Chrome window.
//
//   xvfb-run -a -s "-screen 0 3840x2300x24" node browser_test.mjs <output-dir>
//
// Needs playwright + pngjs, and a Chrome with H.264 (the original media).
// PRESSKIT_URL and CHROME_PATH override the defaults.
//
// Chrome must run headed with Vulkan and WebGPU both on SwiftShader. Under
// --use-angle=swiftshader, or headless, software WebGPU renders correctly but the
// compositor never shows the canvas: even a plain clear comes out blank or
// white. The control below proves presentation works before judging the site.
import {chromium} from 'playwright';
import {PNG} from 'pngjs';
import assert from 'node:assert/strict';
import {mkdir,writeFile} from 'node:fs/promises';
const out=process.argv[2]||'browser-screenshots',url=process.env.PRESSKIT_URL||'http://127.0.0.1:8766/';
await mkdir(out,{recursive:true});
const browser=await chromium.launch({...(process.env.CHROME_PATH?{executablePath:process.env.CHROME_PATH}:{channel:'chrome'}),headless:false,
 args:['--enable-unsafe-webgpu','--enable-features=Vulkan','--use-vulkan=swiftshader','--use-webgpu-adapter=swiftshader']});
const page=await browser.newPage({viewport:{width:1280,height:720},deviceScaleFactor:1,locale:'en-US'});
const faults=[],messages=[],stats=[];
page.on('pageerror',e=>faults.push(`page: ${e}`));
page.on('console',m=>{messages.push(`${m.type()}: ${m.text()}`);if(m.type()==='error')faults.push(`console: ${m.text()}`);});
page.on('response',r=>{if(r.status()>=400)faults.push(`${r.status()} ${r.url()}`);});
const step=s=>console.log(`ok  ${s}`);

// ---- helpers
const until=(what,fn,arg,timeout=60000)=>page.waitForFunction(fn,arg,{timeout}).catch(async e=>{throw Error(`Timed out: ${what}; ${JSON.stringify(await state().catch(()=>null))}`,{cause:e});});
const state=()=>page.evaluate(()=>{const p=presskit.player,v=presskit.video;return {scene:p.scene(),frame:p.frame(),ready:p.ready(),controls:p.controls_y(),counter:p.gallery_counter(),time:v.currentTime,duration:v.duration,paused:v.paused,status:document.querySelector('#status').textContent,music:!presskit.music.paused,cursor:document.querySelector('#gpu').style.cursor,fullscreen:!!document.fullscreenElement};});
const scene=(name,frame)=>until(`${name} ${frame??''}`,([n,f])=>{const p=window.presskit?.player;return p&&p.scene()===n&&(!f||p.frame()===f)&&p.ready()&&p.needed().length===0;},[name,frame]);
const at=async(x,y)=>{const r=await page.locator('#gpu').boundingBox(),s=Math.min(r.width/1280,r.height/720);return [r.x+(r.width-1280*s)/2+x*s,r.y+(r.height-720*s)/2+y*s];};
const move=async(x,y)=>page.mouse.move(...await at(x,y));
const click=async(x,y)=>page.mouse.click(...await at(x,y));
const cues=()=>page.evaluate(()=>window.__cues.splice(0));
const heard=async(...ids)=>{for(const id of ids)await until(`sound ${id}`,d=>window.__cues.some(c=>Math.abs(c.duration-d)<.35),({2:.74,28:.3,52:68.4,154:2.31})[id],15000);return cues();};
function measure(png,name){
 let lit=0,opaque=0;const colors=new Set(),d=png.data;
 for(let i=0;i<d.length;i+=4){if(d[i+3]>=240){opaque++;if(Math.max(d[i],d[i+1],d[i+2])>32){lit++;colors.add(d[i]<<16|d[i+1]<<8|d[i+2]);}}}
 const total=png.width*png.height,r={name,width:png.width,height:png.height,lit:lit/total,opaque:opaque/total,colors:colors.size};stats.push(r);return r;
}
/** The real on-screen pixels must match the stage texture the GPU rendered. */
async function shot(name){
 const gpu=await page.evaluate(async()=>{
  presskit.capturePaused=true;presskit.player.draw(presskit.video,-1);
  const [width,height,data]=await presskit.player.capture_stage();
  let s='';for(let i=0;i<data.length;i+=32768)s+=String.fromCharCode(...data.subarray(i,i+32768));
  return {width,height,data:btoa(s)};
 });
 let screen;
 try{screen=PNG.sync.read(await page.screenshot({path:`${out}/${name}.png`}));}finally{await page.evaluate(()=>{presskit.capturePaused=false;});}
 const m=measure(screen,name),want=Buffer.from(gpu.data,'base64');
 assert.ok(m.lit>.015&&m.opaque>.9&&m.colors>100,`blank screen: ${JSON.stringify(m)}`);
 assert.deepEqual([screen.width,screen.height],[gpu.width,gpu.height]);
 let error=0;for(let i=0;i<want.length;i++)if(i%4!==3)error+=Math.abs(want[i]-screen.data[i]);
 error/=screen.width*screen.height*3;assert.ok(error<1,`${name}: screen differs from the GPU stage by ${error.toFixed(3)}/255`);
}

try{
 // ---- control: can this browser present WebGPU at all?
 await page.goto(new URL('BUILD_INFO.txt',url).href).catch(()=>{});
 await page.setContent('<body style="margin:0;background:#00f"><canvas id=c width=64 height=64></canvas>');
 const adapter=await page.evaluate(async()=>{
  const a=await navigator.gpu?.requestAdapter();if(!a)return null;const d=await a.requestDevice(),c=document.querySelector('#c').getContext('webgpu');
  c.configure({device:d,format:navigator.gpu.getPreferredCanvasFormat(),alphaMode:'opaque'});
  for(let i=0;i<5;i++){await new Promise(requestAnimationFrame);const e=d.createCommandEncoder();e.beginRenderPass({colorAttachments:[{view:c.getCurrentTexture().createView(),loadOp:'clear',storeOp:'store',clearValue:{r:1,g:.5,b:0,a:1}}]}).end();d.queue.submit([e.finish()]);}
  return `${a.info.vendor} ${a.info.architecture}`;
 });
 assert.ok(adapter,'BROWSER SETUP: no WebGPU adapter');
 const pixel=[...PNG.sync.read(await page.screenshot({clip:{x:32,y:32,width:1,height:1}})).data];
 assert.ok(Math.abs(pixel[0]-255)<3&&Math.abs(pixel[1]-128)<3&&pixel[2]<3,`BROWSER SETUP: this Chrome cannot present WebGPU (got ${pixel}); the site was not tested`);
 step(`browser presents WebGPU (${adapter})`);faults.length=0;

 // ---- launcher and intro
 await page.addInitScript(()=>{
  window.__cues=[];const start=AudioBufferSourceNode.prototype.start,stop=AudioBufferSourceNode.prototype.stop;
  AudioBufferSourceNode.prototype.start=function(when=0){this.__cue={duration:this.buffer.duration,when};window.__cues.push(this.__cue);return start.apply(this,arguments);};
  AudioBufferSourceNode.prototype.stop=function(when=0){if(this.__cue)this.__cue.length=when-this.__cue.when;return stop.apply(this,arguments);};
  window.__opened=[];window.open=u=>{window.__opened.push(u);return null;};
 });
 await page.goto(`${url}?debug=1`);await scene('Launcher',1);await move(5,5);await page.waitForTimeout(200);
 assert.equal((await state()).cursor,'default');await shot('launcher');
 await move(533,436);await until('hand cursor',()=>document.querySelector('#gpu').style.cursor==='pointer');
 await click(533,436);await until('intro playback',()=>presskit.video.currentTime>1);
 let s=await state();assert.equal(s.scene,'Intro');assert.ok(s.fullscreen,'intro must be fullscreen');assert.equal(s.cursor,'none');step('launcher, fullscreen, intro video');
 // Let the intro end by itself, as the original does.
 await page.evaluate(()=>{presskit.video.currentTime=presskit.video.duration-.5;});
 const reel=(await heard(52)).find(c=>c.duration>60);
 assert.ok(Math.abs(reel.length-3.6)<.01,`the reel must end after 3.6 s, not ${reel.length}`);
 await scene('Welcome',75);s=await state();assert.ok(s.music);assert.equal(s.status,'');await shot('welcome');step('intro ends into the welcome menu; reel sound fades out');

 // ---- menus: hover and press sounds, no original strobe frames
 for(const [y,name,frame] of [[180,'Wallpapers',81],[300,'Videos',91],[420,'Screens',101],[300,'Videos',91]]){
  await move(700,20);await cues();await page.evaluate(()=>{presskit.frameHistory.length=0;});
  await move(330,y);await heard(28);await click(330,y);await heard(2);await scene(name,frame);
  const seen=await page.evaluate(()=>[...presskit.frameHistory]);assert.ok(seen.every(f=>[75,81,91,101].includes(f)),`blank menu frames shown: ${seen}`);
  await shot(name.toLowerCase());
 }
 // A press dragged off its button must not activate it.
 await move(330,420);await page.mouse.down();await move(700,20);await page.mouse.up();await page.waitForTimeout(300);assert.equal((await state()).scene,'Videos');
 step('menus, button sounds, drag-off cancels');

 // ---- all five trailers
 const controls=async()=>{await move(640+Math.random()*20,600);await until('controls',()=>presskit.player.controls_y()<=621);return (await state()).controls;};
 for(const [id,x,y] of [[1,533,208],[2,712,208],[4,891,208],[5,533,381],[6,712,381]]){
  await cues();await click(x+80,y+40);await heard(154);await scene('Video',95);await until(`trailer ${id}`,()=>presskit.video.currentTime>.7);
  s=await state();assert.ok(!s.music,'music must stop for trailers');assert.ok(new RegExp(`/${id}\\.`).test(await page.evaluate(()=>presskit.video.currentSrc)));
  if(id===1){
   await click(640,await controls()+58);await until('seek',()=>Math.abs(presskit.video.currentTime/presskit.video.duration-.5)<.05);
   await click(245,await controls()+15);await until('pause',()=>presskit.video.paused);const t=(await state()).time;await page.waitForTimeout(400);assert.equal((await state()).time,t);
   await controls();await shot('trailer-paused');
   await page.keyboard.press('Space');await until('resume',()=>!presskit.video.paused);
   await until('idle controls hide with the cursor',()=>presskit.player.controls_y()>=765&&document.querySelector('#gpu').style.cursor==='none');
   await click(1000,await controls()+15);
  }else if(id===2)await page.evaluate(()=>{presskit.video.currentTime=presskit.video.duration-.5;});
  else await page.keyboard.press('Escape');
  await scene('Videos',91);assert.ok((await state()).music,'music must return after a trailer');
 }
 step('5 trailers: play, seek, pause, resume, close button, Escape, natural end');

 // ---- all twenty screenshots
 await click(330,420);await scene('Screens',101);await click(580,200);await scene('Gallery',105);
 for(let i=1;i<=20;i++){
  if(i>1){if(i%2)await page.keyboard.press('ArrowRight');else await click(420,await controls()+15);}
  await until(`screenshot ${i}`,n=>presskit.player.gallery_counter()===`${n} / 20`&&presskit.player.ready()&&!presskit.player.needed().length,i);
 }
 await page.keyboard.press('ArrowRight');await page.waitForTimeout(200);assert.equal((await state()).counter,'20 / 20');
 await controls();await shot('gallery-20');await click(270,await controls()+15);await until('previous',()=>presskit.player.gallery_counter()==='19 / 20');
 await click(1000,await controls()+15);await scene('Screens',101);step('20 screenshots by button and keyboard');

 // ---- wallpapers and website
 await click(330,180);await scene('Wallpapers',81);
 for(let i=0;i<8;i++)await click(526.85+[6,154,301,449][i>>1]+40,(i%2?523:487)+14);
 await click(327,569);const opened=await page.evaluate(()=>window.__opened);
 assert.equal(new Set(opened).size,9);assert.equal(opened[8],'http://www.callofduty.com');
 for(const u of opened.slice(0,8)){const r=await page.request.get(u);assert.equal(r.status(),200);assert.equal((await r.body()).readUInt16BE(0),0xffd8,u);}
 step('8 wallpapers and the website link');

 // ---- resolution changes
 await page.evaluate(()=>document.exitFullscreen());await until('windowed',()=>!document.fullscreenElement);await move(5,5);
 for(const [w,h] of [[2560,1440],[3840,2160],[1280,720]]){
  await page.setViewportSize({width:w,height:h});await until(`${w}x${h}`,([w,h])=>{const c=document.querySelector('#gpu');return c.width===w&&c.height===h;},[w,h]);
  await page.waitForTimeout(300);await shot(`wallpapers-${h}p`);
 }
 step('720p, 1440p and 4K');

 // ---- quit and reopen, then decline
 await page.evaluate(()=>document.querySelector('#stage').requestFullscreen());await until('fullscreen',()=>!!document.fullscreenElement);
 await click(1099,34);await until('quit',()=>document.querySelector('#status').textContent==='Press kit closed.'&&!document.fullscreenElement&&presskit.music.paused);
 await page.click('#retry');await scene('Launcher',1);await click(743,436);await until('decline',()=>document.querySelector('#status').textContent==='Press kit closed.');
 step('quit leaves fullscreen, reopen, decline');
 assert.deepEqual(faults,[]);console.log('Full press kit walkthrough passed');
}finally{
 await writeFile(`${out}/browser-log.json`,JSON.stringify({faults,messages,stats,state:await state().catch(()=>null)},null,2));
 await browser.close();
}
