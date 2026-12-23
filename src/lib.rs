mod symbol;
pub use symbol::Symbol;

pub mod asm;
pub mod ir;

use std::io::{Read, Write};
pub fn interpret(memory: &mut [i64], input: &mut impl Read, output: &mut impl Write) -> std::io::Result<()> {
    
	// int ip = 0, a, b, c, nextIP;
	// char ch;
	// while(0 <= ip) {
	// 	nextIP = ip + 3;
	// 	a = code[ip];
	// 	b = code[ip + 1];
	// 	c = code[ip + 2];
	// 	if(a == -1) {
	// 		scanf("%c", &ch);
	// 		code[b] = (int)ch;
	// 	} else if(b == -1) {
	// 		printf("%c", (char)code[a]);
	// 	} else {
	// 		code[b] -= code[a];
	// 		if(code[b] <= 0)
	// 			nextIP = c;
	// 	}
	// 	ip = nextIP;
	// }

    let mut p = 0;
    while p < memory.len() {
        let a = memory[p];
        let b = memory[p+1];
        let c = memory[p+2];

        p += 3;
        if a == -1 {
            let mut x = [0];
            output.flush()?;
            input.read(&mut x)?;
            memory[b as usize] = x[0] as i64;
        } else if b == -1 {
            output.write(&[memory[a as usize] as u8])?;
        } else {
            memory[b as usize] -= memory[a as usize];
            if memory[b as usize] <= 0 {
                p = c as usize;
            }
        }
    }

    output.flush()?;
    Ok(())
}
