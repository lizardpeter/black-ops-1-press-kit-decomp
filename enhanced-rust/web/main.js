import {installSourceForeground} from './source-foreground.mjs';
import init, { WebPlayer } from './pkg/presskit_web.js';
import { AssetQueue } from './asset-queue.mjs';
import { createAssetResolver } from './asset-urls.mjs';
import { parseCue } from './sound-cue.mjs';
const canvas=document.querySelector('#gpu'),video=document.querySelector('#video'),stage=document.querySelector('#stage');
const status=document.querySelector('#status'),retry=document.querySelector('#retry');
const asset=createAssetResolver(new URL('./assets/',import.meta.url));
const fetchAsset=(path,options={})=>fetch(asset(path),{...options,mode:'cors',credentials:'omit'});
let videoStamp=0,lastVideoCallback=-Infinity;
if(video.requestVideoFrameCallback){const next=(now)=>{videoStamp++;lastVideoCallback=now;video.requestVideoFrameCallback(next);};video.requestVideoFrameCallback(next);}
let player,stopped=false,last=performance.now(),musicWanted=false,mediaGeneration=0,xmlGeneration=0;
const music=new Audio(asset('art/sounds/1.mp3'));music.loop=true;
let audioContext;const buffers=new Map();
function notice(s){status.hidden=!s;status.textContent=s||'';}
function audioUnlock(){if(!audioContext)audioContext=new AudioContext();if(audioContext.state==='suspended')audioContext.resume().catch(()=>{});}
// cue = "id|seconds,left,right;...": the original tag's stereo volume envelope.
// Flash holds the first level, ramps linearly between points, holds the last.
async function sound(cue){
 if(!audioContext)return;
 const {id,points}=parseCue(cue);
 try{
  if(!buffers.has(id))buffers.set(id,fetchAsset(`art/sounds/${id}.mp3`).then(r=>{if(!r.ok)throw Error(r.status);return r.arrayBuffer();}).then(b=>audioContext.decodeAudioData(b)));
  const source=audioContext.createBufferSource();source.buffer=await buffers.get(id);if(stopped)return;
  const start=audioContext.currentTime,merger=audioContext.createChannelMerger(2),splitter=audioContext.createChannelSplitter(2);
  // A mono source feeds both sides, as in Flash.
  const stereo=source.buffer.numberOfChannels>1;source.connect(splitter);
  for(const side of [0,1]){
   const gain=audioContext.createGain();gain.gain.setValueAtTime(points[0].gain[side],start);
   for(const p of points)gain.gain.linearRampToValueAtTime(p.gain[side],start+p.time);
   splitter.connect(gain,stereo?side:0);gain.connect(merger,0,side);
  }
  merger.connect(audioContext.destination);source.start(start);
  const last=points.at(-1);if(last.gain.every(g=>g===0))source.stop(start+last.time);
 }catch(e){buffers.delete(id);console.warn('sound',id,e);}
}
function playMedia(path){const generation=++mediaGeneration;video.pause();video.crossOrigin='anonymous';video.src=asset(path);video.load();video.play().then(()=>{if(generation===mediaGeneration){retry.hidden=true;notice('');}}).catch(e=>{if(generation===mediaGeneration){notice(`Playback needs your input: ${e.message}`);retry.hidden=false;}});}
function stopMedia(){mediaGeneration++;video.pause();video.removeAttribute('src');video.load();retry.hidden=true;}
video.addEventListener('ended',()=>{if(!stopped&&player&&video.ended){player.media_complete();stopMedia();dispatch();}});
video.addEventListener('error',()=>{if(video.getAttribute('src'))notice('Cannot decode or load original video. Escape returns to menu.');});
retry.addEventListener('click',()=>{if(stopped){location.reload();return;}audioUnlock();video.play().then(()=>{retry.hidden=true;notice('');}).catch(e=>notice(e.message));if(musicWanted)music.play().catch(()=>{});});
async function xml(path){const generation=++xmlGeneration;try{const r=await fetchAsset(path);if(!r.ok)throw Error(r.status);const doc=new DOMParser().parseFromString(await r.text(),'application/xml');if(doc.querySelector('parsererror'))throw Error('Invalid XML');if(generation!==xmlGeneration||player.scene()!=='Gallery')return;player.xml_loaded([...doc.querySelectorAll('images > pic > image')].map(e=>{const p=e.textContent.trim().replaceAll(String.fromCharCode(92),'/');return p.startsWith('payload/')?p:p.startsWith('screens/')?`payload/${p}`:`payload/screens/${p}`;}));dispatch();}catch(e){notice(`Gallery XML: ${e.message}`);}}
// The original projector exits here. A page cannot close itself, so leave
// fullscreen, silence everything and offer the only thing left to do.
function quit(){stopped=true;stopMedia();music.pause();audioContext?.close().catch(()=>{});if(document.fullscreenElement)document.exitFullscreen().catch(()=>{});canvas.hidden=true;notice('Press kit closed.');retry.textContent='Reopen';retry.hidden=false;}
function dispatch(){for(const [kind,value] of player.effects())switch(kind){
 case 'fullscreen':stage.requestFullscreen?.().catch(()=>{});break;
 case 'quit':quit();break;
 case 'play':playMedia(value);break;
 case 'stop':stopMedia();break;
 case 'toggle':if(video.paused)video.play().catch(e=>notice(e.message));else video.pause();break;
 case 'seek':if(Number.isFinite(video.duration))video.currentTime=Number(value)*video.duration;break;
 case 'music':musicWanted=value==='1';if(musicWanted)music.play().catch(()=>{});else{music.pause();music.currentTime=0;}break;
 case 'sound':sound(value);break;
 case 'open':window.open(value.startsWith('http://')?value:asset(value),'_blank','noopener,noreferrer');break;
 case 'xml':xml(value);break;
 case 'image':break;
}}
async function load(path,{signal}={}){const r=await fetchAsset(path,{signal});if(!r.ok)throw Error(`${r.status} ${path}`);const b=await createImageBitmap(await r.blob(),{premultiplyAlpha:'none'});try{if(!signal?.aborted)player.upload(path,b);}finally{b.close();}}
const assetsQueue=new AssetQueue(load,{onError:(path,e)=>{console.error(e);if(player.needed().includes(path))notice(`Asset unavailable: ${path}`);}});
function resize(){const r=canvas.getBoundingClientRect();player.resize(Math.max(1,Math.round(r.width*devicePixelRatio)),Math.max(1,Math.round(r.height*devicePixelRatio)));}
function point(e){const r=canvas.getBoundingClientRect();return [(e.clientX-r.left)*canvas.width/r.width,(e.clientY-r.top)*canvas.height/r.height];}
const live=()=>player&&!stopped;
canvas.addEventListener('pointermove',e=>{if(live()&&e.isPrimary){player.pointer_move(...point(e));dispatch();}});
canvas.addEventListener('pointerdown',e=>{if(!live()||!e.isPrimary||e.button!==0)return;audioUnlock();canvas.setPointerCapture(e.pointerId);player.pointer_down(...point(e));dispatch();});
canvas.addEventListener('pointerup',e=>{if(!live()||!e.isPrimary||e.button!==0)return;audioUnlock();canvas.focus();player.pointer_up(...point(e));dispatch();if(e.pointerType==='touch')player.pointer_leave();});
for(const type of ['pointercancel','pointerleave'])canvas.addEventListener(type,()=>{if(live())player.pointer_leave();});
window.addEventListener('keydown',e=>{if(!player||stopped||!['Enter','Escape','ArrowLeft','ArrowRight',' '].includes(e.key))return;e.preventDefault();audioUnlock();if(e.key==='Escape'&&player.scene()==='Intro')stopMedia();player.key(e.key);dispatch();});
function frame(now){if(stopped)return;if(window.presskit?.capturePaused){last=now;requestAnimationFrame(frame);return;}try{player.advance(Math.min(250,now-last));last=now;dispatch();if(stopped)return;const cursor=player.cursor();if(canvas.style.cursor!==cursor)canvas.style.cursor=cursor;if(window.presskit?.frameHistory){const f=player.frame(),h=window.presskit.frameHistory;if(h[h.length-1]!==f){h.push(f);if(h.length>512)h.shift();}}assetsQueue.pump(player.needed(),player.prefetch(),now);player.draw(video,now-lastVideoCallback<100?videoStamp:-2-Math.floor(video.currentTime*30));requestAnimationFrame(frame);}catch(e){notice(`WebGPU: ${e.message||e}`);console.error(e);}}
try{if(!navigator.gpu)throw Error('WebGPU unavailable (use HTTPS or localhost with WebGPU enabled)');await init();const background=await fetchAsset('art/background-source/timeline.pbg');const layered=background.ok;player=await WebPlayer.create(canvas,layered);if(layered){player.install_background(new Uint8Array(await background.arrayBuffer()));await installSourceForeground(player,fetchAsset);}const controlPack=await fetchAsset('art/vector/controls.pkv');if(controlPack.ok){player.install_controls(new Uint8Array(await controlPack.arrayBuffer()));}const launcherPack=await fetchAsset('art/vector/launcher.pkv');if(launcherPack.ok){player.install_launcher(new Uint8Array(await launcherPack.arrayBuffer()));}music.volume=player.music_level();resize();new ResizeObserver(()=>{if(!stopped)resize();}).observe(canvas);notice('');requestAnimationFrame(frame);if(new URLSearchParams(location.search).has('debug'))window.presskit={player,video,music,frameHistory:[],capturePaused:false};}catch(e){notice(`Initialization failed: ${e.message||e}`);console.error(e);}
