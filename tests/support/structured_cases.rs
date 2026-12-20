use super::cases::{Case, hex};
use std::fmt::Write;

pub fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    let mut seed = 0x1800_2026;
    for length in 0..8 {
        let values: Vec<_> = (0..length).map(|_| sample(&mut seed)).collect();
        let first = sample(&mut seed);
        let second = sample(&mut seed);
        let third = sample(&mut seed);
        let array = array("a", &values);
        let mut add = |family: &str, src: String, output: String, drops: Vec<i128>, tag: &str| {
            cases.push(case(
                format!("SD-{length:02}-{family}"),
                src,
                output,
                drops,
                tag,
            ));
        };

        let weighted: i32 = values.iter().enumerate().map(|(i, x)| i as i32 * x).sum();
        add(
            "weighted",
            format!(
                "{array} total=0 For each x at i in a do Set total to total+i*x End for \
                 Display total Yield Sum of x*i for x at i in a End sum"
            ),
            format!("{weighted}\n{weighted}\n"),
            vec![1],
            "ok",
        );
        let filtered: i32 = values
            .iter()
            .enumerate()
            .filter(|&(i, x)| i % 2 == 1 && *x >= first)
            .map(|(i, x)| i as i32 + x)
            .sum();
        add(
            "filtered",
            format!("{array} Yield Sum of x+i for x at i in a where i%2==1 and x>={first} End sum"),
            format!("{filtered}\n"),
            vec![1],
            "ok",
        );
        let mut ordinal = String::new();
        for (i, value) in values.iter().enumerate() {
            writeln!(ordinal, "{i}\n{value}").unwrap();
        }
        writeln!(ordinal, "{length}").unwrap();
        add(
            "copies",
            format!(
                "{array} For each x at i in a do Display i Display x \
                 Set i to {second} Set x to {third} End for Yield length(a)"
            ),
            ordinal,
            vec![1],
            "ok",
        );

        let flag = first >= 0;
        add(
            "field-copy",
            format!(
                "Record Entry(value:Int,flag:Bool,other:Int) \
                 a=New record Entry({first},{flag},{third}) b=a \
                 Set Field named value of b to {second} Set Field named flag of b to not Field named flag of b \
                 Display Field named value of a Display Field named flag of a \
                 Display Field named value of b Display Field named flag of b Yield Field named other of b"
            ),
            format!("{first}\n{flag}\n{second}\n{}\n{third}\n", !flag),
            vec![],
            "ok",
        );
        add(
            "effects",
            format!(
                "Record Entry(x:Int,y:Int) Function note(x:Int) returns Int Display x Return x End function \
                 a=New record Entry(note({first}),note({second})) \
                 Set Field named x of a to note({third}) Yield Field named x of a+Field named y of a"
            ),
            format!("{first}\n{second}\n{third}\n{}\n", second + third),
            vec![],
            "ok",
        );
        add(
            "returned-lanes",
            format!(
                "Record Entry(x:Int,flag:Bool,y:Int) Function make(x:Int,y:Int) returns Entry \
                     Return New record Entry(x,x>=0,y) End function \
                 Function choose(a:Entry,b:Entry) returns Entry \
                     Set Field named y of a to Field named x of b+Field named y of a Return a End function \
                 p=choose(make({first},{third}),make({second},{length})) \
                 Display Field named x of p Display Field named flag of p Yield Field named y of p"
            ),
            format!("{first}\n{flag}\n{}\n", second + third),
            vec![],
            "ok",
        );
        let selected: i32 = values
            .iter()
            .enumerate()
            .filter(|&(_, x)| *x >= second)
            .map(|(i, x)| x * (i as i32 + 1))
            .sum();
        add(
            "plan",
            format!(
                "Record Plan(total:Int,limit:Int) original=New record Plan({first},{second}) plan=original \
                 {array} Set Field named total of plan to \
                 Sum of x*(i+1) for x at i in a where x>=Field named limit of plan End sum \
                 Display Field named total of original Yield Field named total of plan"
            ),
            format!("{first}\n{selected}\n"),
            vec![1],
            "ok",
        );
        let mut before_fault = String::new();
        for i in 0..=length {
            writeln!(before_fault, "{i}").unwrap();
        }
        let drops: Vec<_> = (2..=length as i128 + 2).chain([1]).collect();
        add(
            "fault",
            format!(
                "Record Entry(value:Int,stop:Int) r=New record Entry({third},{length}) \
                 a=newIntArray({},1) For each value at i in a do \
                     own=\"body\" Display i Set Field named value of r to value/(Field named stop of r-i) \
                 End for Yield Field named value of r",
                length + 2
            ),
            before_fault,
            drops,
            "R002",
        );
    }
    let params = (0..62)
        .map(|i| format!("p{i}:Int"))
        .collect::<Vec<_>>()
        .join(",");
    let forwarded = (0..62)
        .map(|i| format!("p{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let initial = (0..62).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    for (id, depth, out, tag) in [
        ("ST-wide", 127, "9\n128\n61\n0\n", "ok"),
        ("ST-wide-limit", 128, "9\n", "R005"),
    ] {
        cases.push(case(
            id.into(),
            format!(
                "Record Packet(a:Int,b:Bool,c:Int,d:Bool,e:Int,f:Bool,g:Int,h:Int) \
                 Function climb(n:Int,p:Packet,{params}) returns Packet \
                     Set Field named a of p to Field named a of p+1 \
                     If n>0 then Set p to climb(n-1,p,{forwarded}) \
                     else Set Field named h of p to p61 End if Return p End function \
                 original=New record Packet(0,true,2,false,4,true,6,7) Display 9 \
                 final=climb({depth},original,{initial}) \
                 Display Field named a of final Display Field named h of final Yield Field named a of original"
            ),
            out.into(),
            vec![],
            tag,
        ));
    }
    cases
}

fn sample(seed: &mut u32) -> i32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 41) as i32 - 20
}

fn array(name: &str, values: &[i32]) -> String {
    let mut code = format!("{name}=newIntArray({},0)", values.len());
    for (i, value) in values.iter().enumerate() {
        write!(code, " Set {name}[{i}] to {value}").unwrap();
    }
    code
}

fn case(id: String, src: String, output: String, drops: Vec<i128>, tag: &str) -> Case {
    let want = format!("{tag}:{}", hex(output.as_bytes()));
    Case {
        id,
        edition: "evolution".into(),
        src,
        input: vec![],
        want: [want.clone(), want],
        drops,
        fail: 0,
    }
}
