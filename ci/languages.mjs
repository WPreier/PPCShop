// Co-author: OpenAI Codex. Check tracked documentation without sending any text off-site.
import {execFileSync} from 'node:child_process';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const git=(...args)=>execFileSync('git',args,{encoding:'utf8'}).split('\0').filter(Boolean);
const tracked=new Set(git('ls-files','-z','*.md'));
for(const path of tracked){
 const partner=path.startsWith('en/')?path.slice(3):'en/'+path;
 assert(tracked.has(partner),'Missing counterpart: '+partner);
 assert(readFileSync(path,'utf8').trim().length>0,'Empty: '+path);
}
if(process.argv[2]){
 const changed=new Set(git('diff','--name-only','-z',process.argv[2],'HEAD','--','*.md'));
 for(const path of changed){
   if(path.startsWith('en/')||!tracked.has(path))continue;
   assert(changed.has('en/'+path),'Update the English version of '+path);
 }
}
console.log(tracked.size/2+' document pairs checked');
