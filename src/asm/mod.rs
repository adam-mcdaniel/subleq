use std::{collections::{BTreeMap, BTreeSet}, io::Write, fmt::{Display, Debug, Formatter, Result as FmtResult}};
use crate::{Symbol, asm::parser::{Line, parse_lines}};
mod parser;
pub use parser::parse;

/// A constant value operand
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Constant {
    /// A literal integer or character
    Literal(i64),
    /// An array of constants
    Array(Vec<Constant>),
    /// An integer constant which solves for
    /// the address of a value at assemble time.
    /// For some values, like addresses of labels and variables,
    /// only the assembler knows the exact address at assemble time.
    /// 
    /// This is useful for indirection.
    /// 
    /// For example, we can use this to get the address of a label,
    /// store it in a variable. then, use that variable to overwrite
    /// the jump address on an unconditional jump. so, we can dynamically
    /// use code to decide what address we'd like to jump to.
    /// 
    /// The same applies to variable addresses, or other pointers.
    AddressOf(Location),
}

impl Constant {
    pub fn size(&self) -> i64 {
        match self {
            Self::Literal(_) | Self::AddressOf(_) => 1,
            Self::Array(cs) => {
                cs.iter().map(|c| c.size()).sum()
            }
        }
    }

    pub fn as_words(&self, addr: i64, layout: &Layout) -> Vec<i64> {
        match self {
            Self::Literal(x) => vec![*x],
            Self::AddressOf(x) => vec![x.solve(addr, layout)],
            Self::Array(cs) => {
                let mut words = vec![];
                let mut i = 0;
                for c in cs {
                    words.extend(c.as_words(addr + i, layout));
                    i += c.size();
                }
                words
            },
        }
    }
}

impl Display for Constant {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::Literal(x) => write!(f, "{x}"),
            Self::AddressOf(x) => write!(f, "&{x}"),
            Self::Array(x) => {
                write!(f, "{{")?;
                for (i, item) in x.iter().enumerate() {
                    if i != 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{item}")?;
                }
                write!(f, "}}")
            }
        }
    }
}

impl From<i64> for Constant {
    fn from(value: i64) -> Self {
        Self::Literal(value)
    }
}

impl From<char> for Constant {
    fn from(value: char) -> Self {
        Self::Literal(value as u8 as i64)
    }
}

impl<T: Into<Constant>> FromIterator<T> for Constant {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self::Array(iter.into_iter().map(Into::into).collect())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Location {
    /// A known, fixed address
    Address(i64),
    /// An address plus an offset
    Offset(Box<Self>, i64),
    /// The address of a variable
    Var(Symbol),
    /// The address of a code label
    Label(Symbol),
    /// The address of the next instruction
    Next,
    /// The address to read/write IO
    Io,
    /// The address to HALT
    Halt
}

impl Location {
    pub const IO_PORT: i64 = -1;
    pub const HALT_LABEL: i64 = -1;

    /// Given the address of this particular location's occurrence
    /// in the memory, and the overall memory layout,
    /// solve for where this location points to
    pub fn solve(&self, addr: i64, layout: &Layout) -> i64 {
        match self {
            Self::Address(x) => *x,
            Self::Offset(x, i) => {
                x.solve(addr, layout) + i
            }

            Self::Var(name) => layout.var(name),
            Self::Label(name) => layout.label(name),
            Self::Next => {
                // First, round addr to a multiple of 3.
                // Then, give the next multiple of 3
                ((addr / 3) + 1) * 3
            }
            Self::Io => Self::IO_PORT,
            Self::Halt => Self::HALT_LABEL
        }
    }
}

impl Display for Location {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        use Location::*;
        match self {
            Address(x) => write!(f, "#{x}"),
            Offset(x, o) => write!(f, "{x}[{o}]"),
            Var(name) => write!(f, "{name}"),
            Label(label) => write!(f, "@{label}"),
            Next => write!(f, "?"),
            Io => write!(f, "IO"),
            Halt => write!(f, "HALT")
        }
    }
}

impl core::ops::Add<i64> for Location {
    type Output = Self;
    fn add(self, rhs: i64) -> Self::Output {
        Self::Offset(self.into(), rhs)
    }
}

impl From<&str> for Location {
    fn from(name: &str) -> Self {
        if name.chars().next() == Some('@') {
            Self::Label(name.into())
        } else {
            Self::Var(name.into())
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Operand {
    Constant(Constant),
    Location(Location),   
}

impl Operand {
    /// Solve for the value to store in memory for this operand,
    /// given the address of this operand and the global memory layout
    pub fn solve(&self, addr: i64, layout: &Layout) -> i64 {
        match self {
            Self::Constant(c) => layout.constant(c),
            Self::Location(x) => x.solve(addr, layout)
        }
    }
}

impl Display for Operand {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        use Operand::*;
        match self {
            Constant(c) => write!(f, "{c}"),
            Location(l) => write!(f, "{l}"),
        }
    }
}

impl From<Location> for Operand {
    fn from(l: Location) -> Self {
        Self::Location(l)
    }
}

impl From<Constant> for Operand {
    fn from(c: Constant) -> Self {
        Self::Constant(c)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Op {
    pub src: Operand,
    pub dst: Operand,
    pub jmp: Operand
}

impl Op {
    pub fn operands(&self) -> [&Operand; 3] {
        [&self.src, &self.dst, &self.jmp]
    }

    pub fn new(src: impl Into<Operand>, dst: impl Into<Operand>) -> Op {
        let result = Op { src: src.into(), dst: dst.into(), jmp: Operand::Location(Location::Next) };
        match (&result.src, &result.dst) {
            (Operand::Constant(Constant::Literal(a)), Operand::Constant(Constant::Literal(b))) if *a == 0 && *b == 0 => {}

            (Operand::Constant(Constant::Literal(a)), Operand::Constant(Constant::Literal(b))) if *a != 0 && *b != 0 => {
                panic!("Cannot use {b} as destination in {result:?}")
            }

            (_, Operand::Constant(b)) => {
                panic!("Cannot use {b:?} as destination in {result:?}")
            }

            _ => {}
        }
        result
    }

    pub fn jmp_to(mut self, l: Location) -> Self {
        self.jmp = Operand::Location(l);
        self
    }
}

impl Display for Op {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        write!(f, "{} {}", self.src, self.dst)?;
        if self.jmp != Operand::Location(Location::Next) {
            write!(f, "{}", self.jmp)?
        }
        Ok(())
    }
}

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Program {
    pub code: Vec<(Symbol, Vec<Op>)>,
    pub variables: Vec<(Symbol, Constant)>,
}

impl Program {
    pub fn new() -> Self {
        Self {
            code: vec![("start".into(), vec![])],
            variables: vec![]
        }
    }

    pub fn has_var(&self, var: impl AsRef<str>) -> bool {
        for (name, _) in &self.variables {
            if name.as_ref() == var.as_ref() {
                return true;
            }
        }
        false
    }

    pub fn has_label(&self, label: impl AsRef<str>) -> bool {
        for (name, _) in &self.code {
            if name.as_ref() == label.as_ref() {
                return true;
            }
        }
        false
    }

    pub fn emit(&mut self, code: impl AsRef<str>) -> anyhow::Result<()> {
        let code = code.as_ref();
        let lines = parse_lines("internal", code)?;
        for line in lines {
            self.emit_line(line);
        }
        // self.code.append(&mut p.code);
        // self.variables.append(&mut p.variables);
        Ok(())
    }

    pub(crate) fn emit_line(&mut self, line: Line) {
        match line {
            Line::Label(name) => {
                self.label(name, vec![]);
            }
            Line::Var(name, val) => { self.var(name, val); }
            Line::Op(op) => match self.code.last_mut() {
                Some((_, ops)) => ops.push(op),
                None => {},
            }
        }
    }

    pub fn label(&mut self, label: impl Into<Symbol>, code: impl Into<Vec<Op>>) -> &mut Self {
        self.code.push((label.into(), code.into()));
        self
    }
    
    pub fn var(&mut self, name: impl Into<Symbol>, c: impl Into<Constant>) -> &mut Self {
        self.variables.push((name.into(), c.into()));
        self
    }

    pub fn layout(&self) -> Layout {
        // The constants used in the program
        let mut labels = BTreeMap::new();
        let mut size = 0;

        for (label, ops) in &self.code {
            labels.insert(label.clone(), size);
            size += (ops.len() * 3) as i64;
        }

        let mut constant_set = BTreeSet::new();
        let mut constants = BTreeMap::new();


        for (_label, ops) in &self.code {
            for op in ops {
                for operand in op.operands() {
                    if let Operand::Constant(c) = operand {
                        constant_set.insert(c.clone());
                    }
                }
            }
        }
        for c in constant_set {
            constants.insert(c.clone(), size);
            size += c.size();
        }

        let mut variables = BTreeMap::new();

        for (name, value) in &self.variables {
            variables.insert(name.clone(), size);
            size += value.size();
        }

        Layout { labels, constants, variables, size }
    }

    pub fn assemble(&self, layout: &Layout) -> Vec<i64> {
        // First, get the layout.
        let mut memory = vec![0; layout.size as usize];

        for (label, ops) in &self.code {
            for (i, op) in ops.iter().enumerate() {
                for (j, operand) in op.operands().iter().enumerate() {
                    let addr = layout.label(label) as usize + i * 3 + j;
                    memory[addr] = operand.solve(addr as i64, &layout);
                }
            }
        }

        for (c, addr) in &layout.constants {
            let words = c.as_words(*addr, &layout);
            for (i, word) in words.into_iter().enumerate() {
                memory[*addr as usize + i] = word;
            }
        }

        for (name, value) in &self.variables {
            let addr = layout.var(name);
            let words = value.as_words(addr, &layout);
            for (i, word) in words.into_iter().enumerate() {
                memory[addr as usize + i] = word;
            }
        }

        memory
    }
}

impl Display for Program {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        let layout = self.layout();
        for (i, x) in self.assemble(&layout).iter().enumerate() {
            if i != 0 && i % 3 == 0 {
                write!(f, "\n")?;
            }
            write!(f, "{x}")?;
            if i % 3 != 2 {
                write!(f, " ")?;
            }
        }
        writeln!(f)
    }
}


impl Debug for Program {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        for (var, val) in &self.variables {
            writeln!(f, "{var} = {val}")?
        }
        for (label, ops) in &self.code {
            writeln!(f, "@{label}:")?;
            for op in ops {
                writeln!(f, "\t{op}")?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Layout {
    pub labels: BTreeMap<Symbol, i64>,
    pub constants: BTreeMap<Constant, i64>,
    pub variables: BTreeMap<Symbol, i64>,
    pub size: i64
}

impl Layout {
    pub fn var(&self, x: &Symbol) -> i64 {
        self.variables.get(x).copied().expect(&format!("Variable {x:?} is not defined"))
    }
    pub fn label(&self, x: &Symbol) -> i64 {
        self.labels.get(x).copied().expect(&format!("Label {x} is not defined"))
    }
    pub fn constant(&self, c: &Constant) -> i64 {
        self.constants.get(c).copied().expect(&format!("Constant {c:?} is not defined"))
    }

    pub fn annotate(&self, memory: &[i64], result: &mut dyn Write) -> anyhow::Result<()> {
        let invert = |m: BTreeMap<_, _>| m.into_iter().map(|(k, v)| (v, k)).collect::<BTreeMap<_, _>>();
        let inverted_labels = invert(self.labels.clone());
        let invert = |m: BTreeMap<_, _>| m.into_iter().map(|(k, v)| (v, k)).collect::<BTreeMap<_, _>>();
        let inverted_constants = invert(self.constants.clone());
        let invert = |m: BTreeMap<_, _>| m.into_iter().map(|(k, v)| (v, k)).collect::<BTreeMap<_, _>>();
        let inverted_variables = invert(self.variables.clone());
        let mut triple_idx = 0;
        let mut showed_constants = false;
        for (i, x) in memory.iter().enumerate() {
            let addr = i as i64;
            if let Some(label) = inverted_labels.get(&addr) {
                write!(result, "\n@{label}:\n")?;
                triple_idx = 0;
            } else if !showed_constants && let Some(label) = inverted_constants.get(&addr) {
                write!(result, "\nCONSTANTS:\n")?;
                triple_idx = 0;
                showed_constants = true;
            } else if let Some(label) = inverted_variables.get(&addr) {
                write!(result, "\n${label}:\n")?;
                triple_idx = 0;
            }

            if triple_idx % 3 == 0 {
                // if result.chars().last() == Some('\t') {
                //     result.pop();
                // } else {
                //     result.push('\n')
                // }
                write!(result, "\n{}:\n", addr);
            }
            write!(result, "{x} ");
            triple_idx += 1;
        }
        // result.trim().to_owned()
        Ok(())
    }
}



#[cfg(test)]
mod tests {
    use std::{assert_eq, collections::VecDeque, io::{Read, Write}};

    use super::{Constant, Location, Op, Program};
    use crate::interpret;

    #[test]
    fn constant_from_iter() {
        let _: Constant = "hello world".chars().collect();
        let _: Constant = vec![1, 2, 3, 4].into_iter().collect();
    }


    #[test]
    fn test_hello_world() {
        use super::Location::*;
        let mut p = Program::new();

        p.label("main", [
            Op::new(Location::from("H"), Io),
            Op::new(Constant::from('i'), Io),
            Op::new(Constant::from('!'), Io),
            Op::new(Constant::from('\n'), Io),
            Op::new(Constant::from(0), Constant::from(0))
                .jmp_to(Location::Halt),
        ]);
        p.var("H", Constant::from('H'));
        let layout = p.layout();
        println!("Layout:\n{layout:#?}");
        
        let mut memory = p.assemble(&layout);
        layout.annotate(&memory, &mut std::io::stdout());
        let mut input = VecDeque::new();
        let mut output = vec![];
        interpret(&mut memory, &mut input, &mut output).expect("Could not interpret");
        assert_eq!(output, vec![
            b'H',
            b'i',
            b'!',
            b'\n',
        ])
    }

    #[test]
    fn test_counter() {
        use super::Location::*;
        let mut p = Program::new();

        p.label("main", [
            Op::new(Constant::from('H'), Io),
            Op::new(Constant::from('i'), Io),
            Op::new(Constant::from('!'), Io),
            Op::new(Constant::from('\n'), Io),
            Op::new(Constant::from(1), Location::from("COUNTER"))
                .jmp_to(Location::Label("done".into())),
            Op::new(Constant::from(0), Constant::from(0))
                .jmp_to(Location::Label("main".into())),
        ]);
        p.label("done", vec![
            Op::new(Constant::from(0), Constant::from(0))
                .jmp_to(Location::Halt),
        ]);
        let count = 10;
        p.var("COUNTER", Constant::from(count));
        let layout = p.layout();
        println!("---PROGRAM---\n{p:#?}\n---\n");
        println!("---LAYOUT---\n{layout:#?}\n---\n");
        
        let mut memory = p.assemble(&layout);
        layout.annotate(&memory, &mut std::io::stdout());
        // println!("---ANNOTATED_MEMORY---\n{}\n---\n", layout.annotate(&memory).trim());
        let mut input = VecDeque::new();
        let mut output = vec![];
        interpret(&mut memory, &mut input, &mut output).expect("Could not interpret");

        let mut expected_result = vec![];
        for _ in 0..count {
            expected_result.extend(&[
                b'H',
                b'i',
                b'!',
                b'\n',
            ])
        }
        assert_eq!(output, expected_result)
    }

    #[test]
    fn test_emit() {
        let mut p = Program::new();
        let count = 5;
        p.emit(format!(r#"
        i = {count}
        @main:
            'H' IO
            'i' IO
            '!' IO
        "#)).unwrap();
        
        p.emit(r#"
            '\n' IO
            1 i @done
            0 0 @main"#).unwrap();

        p.emit(r#"
        @done:
            'B' IO
            'y' IO
            'e' IO
            '!' IO
            '\n' IO
            0 0 HALT
        "#).unwrap();
        
        let layout = p.layout();
        let mut memory = p.assemble(&layout);
        let mut input = VecDeque::new();
        let mut output = vec![];

        
        let mut expected_result = vec![];
        for _ in 0..count {
            expected_result.extend(&[
                b'H',
                b'i',
                b'!',
                b'\n',
            ])
        }
        expected_result.extend(&[
            b'B',
            b'y',
            b'e',
            b'!',
            b'\n',
        ]);
        interpret(&mut memory, &mut input, &mut output).expect("Could not interpret");
        assert_eq!(output, expected_result)
    }

    #[test]
    fn test_pointers() {
        let mut p = Program::new();


        p.emit(r#"
        TMP = 0
        I = 7
        X = 0
        TAPE = {1, 2, 4, 8, 16, 32, 64, 128, 256}
        @start:
            // Index TAPE with I, store in X

        @get_start:
            @get.src @get.src
            
        @add_tape_ptr:
            TMP TMP
            &TAPE TMP
            TMP @get.src // Add I to address in @index.src
            TMP TMP
        @add_idx:
            TMP TMP
            I TMP
            TMP @get.src // Add I to address in @index.src
            TMP TMP
        @get:
            TAPE TMP
            TMP X

        @done_with_get:
            X IO
            0 0 HALT
        "#).unwrap();

        let layout = p.layout();
        let mut memory = p.assemble(&layout);
        // println!("---ANNOTATED_MEMORY---\n{}\n---\n", layout.annotate(&memory).trim());
        let mut input: VecDeque<u8> = VecDeque::new();
        let mut output: Vec<u8> = vec![];

        interpret(&mut memory, &mut input, &mut output).expect("Could not interpret");
        println!("{output:?}");
        assert_eq!(output, vec![128])


    }
}