const fs=require("node:fs");
function compare(read) {
 const assert=require("node:assert/strict");
 const ledger = "tests/specification/";
 const rows = name => read(ledger+name).split(/\r?\n/).filter(l=>/^\| (?:T|SC|GC|PF)-\d+ \|/.test(l)).map(l=>l.split("|").map(c=>c.trim()));
 const historical = new Map([...rows("GENESIS-TEST-CASES.md"),...rows("SEMANTIC-CONFORMANCE-CASES.md")].map(r=>[r[1],r[2]]));
 const named = new Map(JSON.parse(read("experiments/grammar-validation/fixtures.json")).map(r=>[r.name,r.source.replaceAll("\r","\\r").replaceAll("\n","\\n").replaceAll("\t","\\t")]));
 const fixture = new Map(read("tests/data/genesis.tsv").trimEnd().split(/\r?\n/).slice(1).map(l=>{const r=l.split("\t");return [r[0]+"/"+r[1],r]}));
 let variants=0;
 for(const [,id,description,p32,p64,status] of rows("GENESIS-CONFORMANCE-BASELINE.md")) {
    if(status!=="ACTIVE") continue;
    const field=historical.get(id)??description;
    let inputs=[...field.matchAll(/`([^`]+)`/g)].map(m=>m[1]);
    if(field.startsWith("fixture ")) inputs=inputs.map(n=>named.get(n));
    if(id==="GC-001") inputs=[5,3,2].flatMap(n=>["English","symbolic","mixed"].map(style=>named.get("SYL-004-"+style).replace(/\b5\b/,String(n))));
    if(id==="GC-022") inputs=["Yield 12"];
    if(id==="GC-023") inputs=["Yield if false then 1 / 0 else 6"];
    if(id==="GC-024") inputs=[inputs[0].split(": ")[1]];
    if(id==="GC-026") inputs=inputs[0].split(" versus ");
    if(id==="SC-024") inputs=inputs[0].slice(8).split(" and separately unit B: ");
    if(id==="T-040") inputs=["<empty>"];
    if(id==="T-019") inputs=Array(3).fill(inputs[0]);
    assert.ok(inputs.length,id);
    for(const [n,source] of inputs.entries()){
        function observation(raw){
            if(id==="GC-001") return n<3?"12":"0";
            if(id==="GC-022") return "12";
            if(id==="GC-023") return "6";
            if(id==="SC-024") return n===0?"1":"G001";
            const part=raw.split(" / ")[n]??raw;
            return part.match(/^(?:OK |RUN |STATIC )?(G\d{3}|R\d{3}|-?\d+)/)?.[1];
        }
        const key=id+"/"+(n+1), actual=fixture.get(key);
        assert.ok(actual,key);fixture.delete(key);
        const expanded=source.startsWith("expr ")?"Yield "+source.slice(5)+".":source.startsWith("guard ")?"Yield if "+source.slice(6)+" then 1 else 0.":source;
        assert.equal(actual[7],expanded,key);
        assert.deepEqual(actual.slice(2,4),[observation(p32),observation(p64==="same"?p32:p64)],key);
        variants++;
    }
 }
 assert.equal(fixture.size,0);
 return variants;
}
console.log("Verified fixture translations:",compare(p=>fs.readFileSync(p,"utf8")));
