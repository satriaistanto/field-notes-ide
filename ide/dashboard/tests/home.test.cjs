const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const api=fs.existsSync('out/model.js') ? require('../out/model.js') : {};
test('home only takes an empty start, never a file or a restored tab',()=>{
 assert.equal(typeof api.shouldOpen,'function');
 assert.equal(api.shouldOpen(true,[0,0]),true);
 assert.equal(api.shouldOpen(false,[0]),false);
 assert.equal(api.shouldOpen(true,[0,1]),false);
 assert.equal(api.shouldOpen(true,[0],true),false,'do not reopen Home in a project');
});
test('local, distinct project paths only; recent wins over directory listing',()=>{
 assert.deepEqual(api.combine(['/a','/a','/b'],['/b','/c','relative']),[{path:'/a',recent:true},{path:'/b',recent:true},{path:'/c',recent:false}]);
 assert.equal(api.combine([],Array.from({length:20},(_,i)=>'/dir/'+i)).length,6);
});
test('names cannot inject markup',()=>{
 assert.equal(api.escapeHTML(`Tom & <img src="oops">`),'Tom &amp; &lt;img src=&quot;oops&quot;&gt;');
});
