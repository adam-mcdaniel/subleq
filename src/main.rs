use subleq::{asm, ir, interpret};
use std::{fs::{File, read_to_string}, io::Write, path::{Path, PathBuf}};
use clap::{Parser, ValueEnum};

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Args {
    /// Optional name to operate on
    input: String,

    #[arg(value_enum)]
    target: Option<Target>,
    
    #[arg(short, long)]
    output: Option<String>,
    
    #[arg(short, long, default_value_t = 30000)]
    stack_size: usize
}

#[derive(Default, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
enum Target {
    /// Raw subleq output
    #[default]
    Subleq,
    /// Subleq annotated with label addresses and memory layout
    AnnotatedSubleq,
    /// Output subleq assembly, helpful for seeing the IR lowered before
    /// compiled directly to subleq
    SubleqAssembly,

    /// Interpret the program
    Interpret
}



fn compile_ir(args: &Args) -> anyhow::Result<()> {
    let code = read_to_string(&args.input)?;
    let p = ir::parse(&args.input, &code)?;
    let p = p.compile(args.stack_size);
    let layout = p.layout();
    // p
    use Target::*;
    let mut output: Box<dyn Write> = match &args.output {
        Some(file) => Box::new(File::create(file)?),
        None => Box::new(std::io::stdout())
    };
    match args.target.unwrap_or_default() {
        Subleq => {
            write!(output, "{}", p)?;
        }
        AnnotatedSubleq => {
            let code = p.assemble(&layout);
            layout.annotate(&code, &mut output)?;
        }
        SubleqAssembly => {
            write!(output, "{:?}", p)?;
        }
        Interpret => {
            let mut memory = p.assemble(&layout);
            interpret(&mut memory, &mut std::io::stdin(), &mut std::io::stdout())?;
        }
    }

    Ok(())
}

fn compile_asm(args: &Args) -> anyhow::Result<()> {
    let code = read_to_string(&args.input)?;
    let p = asm::parse(&args.input, &code)?;
    let layout = p.layout();
    // p
    use Target::*;
    let mut output: Box<dyn Write> = match &args.output {
        Some(file) => Box::new(File::create(file)?),
        None => Box::new(std::io::stdout())
    };
    match args.target.unwrap_or_default() {
        Subleq => {
            write!(output, "{}", p)?;
        }
        AnnotatedSubleq => {
            let code = p.assemble(&layout);
            layout.annotate(&code, &mut output)?;
        }
        SubleqAssembly => {
            write!(output, "{:?}", p)?;
        }
        Interpret => {
            let mut memory = p.assemble(&layout);
            interpret(&mut memory, &mut std::io::stdin(), &mut std::io::stdout())?;
        }
    }

    Ok(())
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    let path = PathBuf::from(&args.input);
    match path.extension().and_then(std::ffi::OsStr::to_str) {
        Some("squire") => {
            compile_ir(&args)?;
            std::io::stdout().flush()?;
            eprintln!("Successfully compiled {}", args.input)
        }
        Some("sq") => {
            compile_asm(&args)?;
            std::io::stdout().flush()?;
            eprintln!("Successfully assembled {}", args.input)
        }
        _ => {
            if compile_ir(&args).is_ok() {
                std::io::stdout().flush()?;
                eprintln!("Successfully compiled {}", args.input)
            } else if compile_asm(&args).is_ok() {
                std::io::stdout().flush()?;
                eprintln!("Successfully assembled {}", args.input)
            } else {
                eprintln!("Could not compile or assemble file {}", args.input)
            }
        }
    }
    
    Ok(())
}