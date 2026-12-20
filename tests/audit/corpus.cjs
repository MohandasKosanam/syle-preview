const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
function generator(seed) {
    return n => {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
        return seed % n;
    };
}
const min64 = "-9223372036854775808", max64 = "9223372036854775807";
const min32 = "-2147483648", max32 = "2147483647";
function limits(width) {
    const half = 1n << BigInt(width - 1);
    return [-half, half - 1n];
}
// Trees are authored before source is rendered. The oracle never tokenizes Syle.
function expected(tree, bindings, width) {
    const [lo, hi] = limits(width);
    const fits = n => n >= lo && n <= hi;
    function literalsFit(e) {
        if (Array.isArray(e)) return e.slice(1).every(literalsFit);
        return !/^-?\d+$/.test(e) || fits(BigInt(e));
    }
    if (![...Object.values(bindings), tree].every(literalsFit)) return "G008";
    function evaluate(e) {
        if (typeof e === "boolean") return e;
        if (!Array.isArray(e)) return BigInt(bindings[e] ?? e);
        const [op, a, b, c] = e;
        const left = evaluate(a);
        if (op === "if") return evaluate(left ? b : c);
        const right = evaluate(b);
        if (op === ">") return left > right;
        if (op === "==") return left === right;
        if (op === "/" && right === 0n) throw new RangeError("R002");
        assert.ok(op === "+" || op === "/");
        const value = op === "+" ? left + right : left / right;
        if (!fits(value)) throw new RangeError("R001");
        return value;
    }
    try { return String(evaluate(tree)); }
    catch (e) { if (e instanceof RangeError && /^R00[12]$/.test(e.message)) return e.message; throw e; }
}
function render(tree, bindings, i, symbolic) {
    const names = symbolic ? {x:"alpha_"+i, y:"beta_"+i, z:"answer_"+i} : {x:"x"+i,y:"y"+i,z:"z"+i};
    function expression(e) {
        if (!Array.isArray(e)) return String(names[e] ?? e);
        const [op,a,b,c] = e;
        const alias = !symbolic && op === "+" ? "plus" : !symbolic && op === ">" ? "exceeds" : op;
        if (op === "if") return "(if "+expression(a)+" then "+expression(b)+" else "+expression(c)+")";
        return "("+expression(a)+" "+alias+" "+expression(b)+")";
    }
    const bind = (key,rhs) => symbolic ? names[key]+" = "+rhs+"." : "Let "+names[key]+" be "+rhs;
    const lines = [bind("x",bindings.x),bind("y",bindings.y),bind("z",expression(tree)),
        symbolic ? "Yield ("+names.z+")." : "Yield "+names.z];
    return lines.join(symbolic ? ["\r\n","\n","\t","\r\n\r\n"][i%4] : " ");
}
function pairs() {
    const pick = generator(7007);
    const rows = [];
    function operand(depth) {
        if (!depth || pick(4) === 0) return ["x","y","-0",String(pick(47)-23)][pick(4)];
        return [pick(3) === 0 ? "/" : "+",operand(depth-1),operand(depth-1)];
    }
    for (let i=0;i<256;i++) {
        const bindings = {x:String(pick(301)-150),y:String(pick(211)-105)};
        const a=operand(2), b=operand(2), guard=[">",a,b], divZero=["/","x","0"], over=["+",max64,"1"];
        const choices=[
            ["if",guard,a,b], ["if",["==",guard,false],b,a], ["+",a,["/",b,"-3"]],
            ["if",true,a,divZero], ["if",false,over,b], ["+",over,divZero], ["+",divZero,over],
            ["/",min64,"-1"], ["+",min64,"-1"], ["/",min32,"-1"], ["+",max32,"1"],
            ["if",[">",min64,max64],"y","x"], ["if",["==","-0","0"],["/","-7","3"],"x"],
            ["if",["==",guard,[">","y","x"]],["+",a,b],["/",b,"-2"]],
            ["if",false,"2147483648",["if",guard,"x","y"]],
            ["+",min32,"-1"], ["if",true,max64,min64], ["if",false,max64,min64],
            ["if",["==","x","y"],"0",["/",a,"y"]], ["+",a,b]
        ];
        const tree=choices[i%choices.length];
        rows.push(["D"+i,render(tree,bindings,i,false),render(tree,bindings,i,true),
            expected(tree,bindings,32),expected(tree,bindings,64)]);
    }
    assert.equal(new Set(rows.flatMap(r=>r.slice(1,3))).size,512);
    return rows;
}
function malformed() {
    const rows=[];
    for(let i=0;i<72;i++) {
        const name="item"+i, prefix=name+"="+i+" ";
        const forms=[
            ["G004","Yield 1 +"], ["G006","Yield (1 2)"], ["G013","Let plus be 1 Yield 0"],
            ["G009",name+"=1 Yield 0"], ["G008","Yield 01"], ["G011",""],
            ["G006","Yield (1"], ["G006","Yield if true then 1"], ["G002","yield 1"],
            ["G007",Buffer.from([0x59,0x69,0x65,0x6c,0x64,0x20,0xc0,0xaf])],
            ["G008","Yield 10"+name], ["G007","Yield π"], ["G012","Yield it"],
            ["G001","Yield missing"+i], ["G005","Yield if true then 0 else false"],
            ["G008","Yield if true then 0 else 9223372036854775808"],
            ["G006","Yield ("+name+" + 1"], ["G002","yield "+name],
            ["G006","Yield if true else 1 else 2"], ["G013","Let true = 1 Yield 0"],
            ["G010","Yield "+name+".."], ["G004","Yield "+name+" /"]
        ];
        for(const [j,[code,tail]] of forms.entries())
            rows.push(["M"+i+"-"+j,Buffer.concat([Buffer.from(prefix),Buffer.from(tail)]),code]);
    }
    return rows;
}
function historical() {
    const rows=[];
    const statements=["Let left be 7","right = 5","total = left plus right","Yield if total > 10 then total else 0"];
    for(let mask=0;mask<16;mask++) for(const [j,sep] of [" ","\t","\n","\r\n\r\n"].entries())
        rows.push(["L"+mask+"-"+j,statements.map((s,k)=>s+((mask>>k)&1?".":"")).join(sep),"12"]);
    const pick=generator(606);
    for(let i=0;i<32;i++){
        const a=pick(201)-100,b=pick(61)-30,limit=pick(101)-50,d=pick(9)-4;
        const sum=BigInt(a+b), chosen=sum>BigInt(limit);
        const outcome=chosen ? i%4===0?"R001":d===0?"R002":String(sum/BigInt(d)):a===b?"-1":String(sum-2n);
        const x="a_"+i,y="b_"+i,z="sum_"+i;
        const arm=i%4===0?max64+" + 1":z+" / "+d;
        const lines=["Let "+x+" be "+a,y+" = "+b,"Let "+z+" = "+x+" + "+y,
            "Yield if "+z+" exceeds "+limit+" then "+arm+" else (if "+x+" == "+y+" then -1 else "+z+" plus -2)"];
        rows.push(["H"+i,lines.map(s=>s+(pick(2)?".":"")).join([" ","\r\n","\t"][pick(3)]),outcome]);
    }
    return rows;
}
function prepare(dir) {
    const hex = text=>Buffer.from(text).toString("hex");
    fs.writeFileSync(path.join(dir,"pairs.tsv"),pairs().map(([id,a,b,x,y])=>[id,hex(a),hex(b),x,y].join("\t")).join("\n")+"\n");
}
module.exports={pairs,malformed,historical,prepare};
