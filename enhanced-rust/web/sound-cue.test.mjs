import test from 'node:test';import assert from 'node:assert/strict';
import {parseCue} from './sound-cue.mjs';
test('decodes the authored reel fade',()=>assert.deepEqual(parseCue('52|1.954286,1.000000,1.000000;3.600000,0.000000,0.000000'),{id:52,points:[{time:1.954286,gain:[1,1]},{time:3.6,gain:[0,0]}]}));
test('rejects malformed cues',()=>{for(const bad of ['52','x|0,1,1','2|0,1'])assert.throws(()=>parseCue(bad));});
