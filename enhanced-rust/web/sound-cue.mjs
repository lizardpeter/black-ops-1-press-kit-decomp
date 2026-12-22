/// Decode the core's `id|seconds,left,right;...` cue description.
export function parseCue(text){
 const [id,envelope]=text.split('|');
 const points=(envelope||'').split(';').map(p=>p.split(',').map(Number)).map(([time,left,right])=>({time,gain:[left,right]}));
 if(!/^\d+$/.test(id)||points.some(p=>![p.time,...p.gain].every(Number.isFinite)))throw Error(`Invalid sound cue: ${text}`);
 return {id:Number(id),points};
}
