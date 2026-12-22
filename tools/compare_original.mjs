// Run the original SWFs in Ruffle and capture every screen and the audio level.
//
//   node compare_original.mjs <dir> <output>
//
// <dir> holds launcher.swf, COD7-DVD.swf, payload/ and ruffle/ (the npm package
// @ruffle-rs/ruffle). Needs playwright and Chrome (CHROME_PATH). Ruffle cannot
// decode the MP4s, so the served movie has one byte changed, in memory only:
// frame 1's stop() becomes play(), which skips the intro video.
// See docs/original-comparison.md for results.
import {chromium} from 'playwright';
import http from 'node:http';import zlib from 'node:zlib';import path from 'node:path';
import {readFile,mkdir,writeFile} from 'node:fs/promises';
const [root,out]=process.argv.slice(2);await mkdir(out,{recursive:true});
async function movie(){
 let d=await readFile(path.join(root,'COD7-DVD.swf'));
 if(d.subarray(0,3).toString()==='CWS')d=Buffer.concat([Buffer.from('F'),d.subarray(1,8),zlib.inflateSync(d.subarray(8))]);
 let at=485762;if(d[at]!==0x88)throw Error('frame 1 constant pool not found');at+=3+d.readUInt16LE(at+1);
 if(d[at]!==0x07)throw Error('frame 1 stop() not found');d[at]=0x06;return d;
}
const page_html=`<style>html,body{margin:0;background:#000}ruffle-player{width:1280px;height:720px}</style><body><script>window.RufflePlayer={config:{autoplay:'on',unmuteOverlay:'hidden',splashScreen:false,preferredRenderer:'webgl',letterbox:'off',contextMenu:'off'}}</script><script src="ruffle/ruffle.js"></script><script>const p=RufflePlayer.newest().createPlayer();document.body.append(p);p.load({url:'launcher.swf'})</script>`;
const types={'.wasm':'application/wasm','.js':'text/javascript','.swf':'application/x-shockwave-flash','.xml':'text/xml','.jpg':'image/jpeg'};
const server=http.createServer(async(q,r)=>{
 const name=decodeURIComponent(new URL(q.url,'http://x').pathname);
 try{
  if(name==='/'){r.setHeader('content-type','text/html');return r.end(page_html);}
  const file=path.join(root,path.normalize(name));const body=name==='/COD7-DVD.swf'?await movie():await readFile(file);
  r.setHeader('content-type',types[path.extname(file)]||'application/octet-stream');r.end(body);
 }catch{r.statusCode=404;r.end();}
});
await new Promise(ok=>server.listen(0,'127.0.0.1',ok));
const browser=await chromium.launch({...(process.env.CHROME_PATH?{executablePath:process.env.CHROME_PATH}:{channel:'chrome'}),headless:false,args:['--autoplay-policy=no-user-gesture-required','--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const page=await browser.newPage({viewport:{width:1280,height:720}});
await page.route('**/*.mp4',r=>r.abort());
await page.addInitScript(()=>{
 const connect=AudioNode.prototype.connect,meters=new WeakMap();window.levels=[];
 AudioNode.prototype.connect=function(to,...rest){
  if(to instanceof AudioDestinationNode){
   let meter=meters.get(to);
   if(!meter){meter=to.context.createAnalyser();meter.fftSize=16384;meters.set(to,meter);const f=new Float32Array(16384);
    setInterval(()=>{meter.getFloatTimeDomainData(f);window.levels.push([performance.now()/1000,Math.sqrt(f.reduce((s,x)=>s+x*x,0)/f.length)]);},200);}
   connect.call(this,meter);
  }
  return connect.call(this,to,...rest);
 };
});
const wait=ms=>page.waitForTimeout(ms),park=()=>page.mouse.move(700,15);
const click=async(x,y)=>{await page.mouse.move(x,y);await wait(250);await page.mouse.down();await wait(80);await page.mouse.up();};
const shot=async name=>{await wait(400);await page.screenshot({path:path.join(out,name+'.png')});};
await page.goto(`http://127.0.0.1:${server.address().port}/`);await page.waitForSelector('ruffle-player');await wait(6000);await shot('launcher');
// Fail loudly instead of comparing pictures of the launcher.
const loaded=page.waitForResponse(r=>r.url().endsWith('/COD7-DVD.swf'),{timeout:15000});
const start=await page.evaluate(()=>performance.now()/1000);
await click(143,226);await loaded;await wait(16000);await park();await shot('welcome');
for(const [name,y] of [['wallpapers',180],['videos',300],['screens',420]]){await click(330,y);await wait(1500);await park();await shot(name);}
await page.mouse.move(580,200);await shot('screens-hover');await click(580,200);await wait(3000);await page.mouse.move(640,600);await wait(1200);await shot('gallery-1');
await click(1000,635);await wait(1500);await click(330,300);await wait(1500);await page.mouse.move(620,250);await shot('videos-hover');
await click(620,250);await wait(2500);await page.mouse.move(640,600);await wait(1200);await shot('trailer');
const levels=(await page.evaluate(()=>window.levels)).filter(l=>l[0]>=start).map(([t,v])=>[+(t-start).toFixed(2),+v.toFixed(5)]);
await writeFile(path.join(out,'audio.json'),JSON.stringify(levels));
await browser.close();server.close();console.log(`Captured the original in ${out}`);
