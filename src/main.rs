use std::{env::*, process::exit};


fn compile_ir(filename: &str, code: String) {
    use subleq::ir::*;
    let p = IRProgram::new(code);
    let p = p.compile(30000);
    let layout = p.layout();
    let output = p.assemble(&layout);
    // interpret(&mut output, &mut std::io::stdin(), &mut std::io::stdout());
    eprintln!("{}", layout.annotate(&output));
    for i in output {
        println!("{i} ")
    }
}

fn compile_asm(filename: &str, code: String) {
    use subleq::asm::parse;
    let p = parse(filename, code);
    let layout = p.layout();
    let output = p.assemble(&layout);
    // interpret(&mut output, &mut std::io::stdin(), &mut std::io::stdout());
    eprintln!("{}", layout.annotate(&output));
    for i in output {
        println!("{i} ")
    }
}

fn main() {
    // println!()
    let argv = args().collect::<Vec<_>>();
    if argv.len() != 2 {
        eprintln!("Usage: ./sqasm <input>");
        exit(1)
    }
    let code = std::fs::read_to_string(&argv[1]).unwrap();
    // let p = parse(&argv[1], code);
    // let layout = p.layout();
    // let mut output = p.assemble(&layout);
    // // interpret(&mut output, &mut std::io::stdin(), &mut std::io::stdout());
    // eprintln!("{}", layout.annotate(&output));
    // for i in output {
    //     println!("{i} ")
    // }

    // compile_asm(&argv[1], code);
    compile_ir(&argv[1], code)
}