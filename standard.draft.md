# Draft!

This document should be understood in the context of Linux running on the x86-64 architecture.

This document describes the Plang programming language standard and its sub-libraries: core, collection, and std.
It also aligns Plang with the fasmg standards in the context of fasm2, on which Plang is based.

Inheritance and Dependencies.
Plang (https://github.com/glabsdr/plang) is a child branch of the fasm2 master branch (https://github.com/tgrysztar/fasm2) as of December 26, 2026.
The fasm2 source code serves as the software foundation that implements low-level interaction with the hardware and certain operating system structures. Specifically, Plang inherits the part of fasm2 responsible for compiling programs under Linux on the x86-64 architecture.
Plang is being developed from the point described in this paragraph and does not intend to maintain mandatory backward compatibility with fasm2, as it is evolving as an independent project.

# Philosophy and Goals
This section outlines a number of principles upon which the project is based.
1. Preserving direct assembly access. This means that Plang retains the features implemented in fasm2 unchanged.
2. Fasm2 in use. Describes that part of which used to transpile Plang into assembly
3. Transpiling. The compiler and the files produced as a result of compilation must be as space-efficient as possible in terms of disk usage.
4. Memory. The language aims to use static data structures and to maximize the use of pointers, rather than manipulating the data itself.
5. Controllable Level of Abstraction. A user of the language can freely choose the level of abstraction above the hardware in any part of their program.
6. Rust Compatibility. A program written in Plang can be used in a Rust project. A library, crate, or module written in Rust can be used in a Plang project.

# The goals described above lead to the following structure of the standard:
1. Reduced fasm2 — describes the properties inherited from the parent project.
2. Transpilation — describes the language syntax, the linking process, and the conversion of high-level code into assembly instructions.
3. Core — describes Plang’s memory organization and the structure of the `core` library.
4. Abstraction—describes the `collection` and `std` libraries.
5. Describes—mechanisms for ensuring compatibility with the Rust programming language infrastructure.



# Reduced fasm2

This document describes a reduced version of fasm2: the `fasm/` engine and the `include/` packages, limited to Linux on x86-64.

Anything not listed here is not part of the standard, even if it exists in the original fasm2.

## 1. Basis

| Property | Value |
|---|---|
| Original | fasm2, commit `0b7b348` (2026-10-31) |
| Engine version | `g.l8vn` |
| Host | Linux x86-64 |
| Output | flat binary; ELF, ELF64 and ELFx32 images |

The reduction only removes files. Every remaining file in `fasm/` and `include/` is byte-identical to the original, so valid code within the scope of this document behaves exactly as it does in fasm2.

The assembler has two levels:

1. **Engine** (`fasmg.x64`): the macro language, expressions, data and output. It contains no processor instructions.
2. **Packages** (`include/`): the x86 instruction set, output formats and convenience syntax, written in the engine's own language.

`fasm2.inc` MUST be included before any other source. It loads every package except `macro/struct.inc`, enables all instruction sets and leaves the encoder in 16-bit mode until `use64` or a `format` directive changes it. `format.inc` cannot be used on its own.

## 2. Command line

```
fasmg.x64 source [output] [options]
```

| Option | Meaning | Default |
|---|---|---|
| `-p limit` | maximum number of passes | 100 |
| `-e limit` | maximum number of displayed errors | 1 |
| `-r limit` | maximum stack depth | 10000 |
| `-v flag` | verbosity, 0 to 2 | 0 |
| `-i command` | insert a line at the beginning of the source | |
| `-n` | hide the logo and summary | |

Exit codes: `0` success, `1` usage shown, `2` assembly failed, `3` fatal error (out of memory, or output not written).

Include files are also searched for in the `INCLUDE` environment variable, a list of paths separated by `;`. A typical call:

```
INCLUDE=include ./fasmg.x64 -i "include 'fasm2.inc'" main.asm main
```

## 3. Lexical elements

- One statement per line. `;` starts a comment, `\` at the end of a line continues it.
- Special characters: `+ - / * = < > ( ) [ ] { } : ? ! , . | & ~ # ` `` ` `` ` \ ;`
- Names are case-sensitive. A `?` after the name in its definition makes it case-insensitive.
- A name starting with `.` belongs to the last label that does not start with a dot.
- Strings use `'…'` or `"…"`.

| Number | Forms |
|---|---|
| Hexadecimal | `0FFh`, `0xFF`, `$FF` |
| Binary | `101b` |
| Octal | `17o`, `17q` |
| Decimal | `12`, `12d` |
| Floating point | `1.5`, `1e3`, `1.5f` |

Digits may be separated with `_` or `'`. Integers have arbitrary precision; range is checked only when a value is stored.

## 4. Expressions

A higher number binds tighter.

| Priority | Operators |
|---|---|
| 0 | `string` (unary) |
| 1 | `+` `-` (binary and unary) |
| 2 | `*` `/` |
| 3 | `mod` |
| 4 | `and` `or` `xor` `bappend` |
| 5 | `shl` `shr` `bswap` |
| 6 | `not` `bsf` `bsr` (unary) |
| 7 | `element` `scale` `metadata` |
| 8 | `elementof` `scaleof` `metadataof` (right-associative) |
| 10 | `float` `trunc` `sizeof` `lengthof` `elementsof` (unary) |

These priorities differ from C: `mod` binds tighter than `*`, and `and`, `or`, `xor` bind tighter than arithmetic. `2+3*4 mod 3` is 5.

Integer division truncates toward zero.

### Conditions

- Comparison: `=` `<>` `<` `>` `<=` `>=`
- Logic: `&` (and), `|` (or), `~` (not). `&&` and `||` are not available.
- `defined x`, `definite x`, `used x`: state of a symbol
- `a eq b`, `a eqtype b`, `a relativeto b`: value, type and base comparison

### Built-in values

| Symbol | Meaning |
|---|---|
| `$` | current address |
| `$$` | base address of the current area |
| `$@` | current address, not counting trailing reserved data |
| `$%` | current offset in the output |
| `$%%` | output offset, not counting trailing reserved data |
| `%`, `%%` | current and total number of repetitions |
| `%t`, `__time__` | assembly timestamp |
| `__file__`, `__line__`, `__source__` | current file, line and main source |

Size names: `byte` 1, `word` 2, `dword` 4, `pword`/`fword` 6, `qword` 8, `tword`/`tbyte` 10, `dqword`/`xword` 16, `qqword`/`yword` 32, `dqqword`/`zword` 64.

## 5. Symbols

| Form | Meaning |
|---|---|
| `x:` | label at the current address |
| `label x:size at address` | label with explicit size and address |
| `x = v` | numeric variable, may be reassigned |
| `x := v` | constant, defined once |
| `x =: v` | new value stacked over the previous one |
| `x equ text`, `define x text` | stacked symbolic value |
| `x reequ text`, `redefine x text` | replaces the symbolic value |
| `restore x` | returns to the previous value |
| `element x` | independent variable term, used for registers and relocatable bases |
| `namespace n` … `end namespace` | scope; its members are accessed as `n.x` |

Constants and labels may be used before they are defined. The engine repeats passes until all values are stable.

## 6. Control directives

| Directive | Meaning |
|---|---|
| `if` / `else if` / `else` / `end if` | conditional assembly |
| `match pattern, text` / `else match` / `end match` | pattern matching |
| `rmatch`, `rawmatch` | matching without expanding symbolic values |
| `while cond` / `end while` | conditional loop |
| `repeat n, i:start` / `end repeat` | counted loop; `rept` is a synonym |
| `iterate x, list` / `end iterate` | loop over a list; `irp` is a synonym |
| `irpv v, symbol` / `end irpv` | loop over all stacked values of a symbol |
| `irps v, text` / `end irps` | loop over the symbols of a text |
| `indx n` | selects the active item inside a list loop |
| `break` | leaves the loop |
| `times n instruction` | repeats one instruction; `%` is the counter |
| `postpone` / `end postpone` | assembles the block at the end of the source |
| `postpone ?` | delays the block until all other work is complete |
| `eval text, …` | assembles text built from strings |
| `include 'file'` | assembles another file |
| `assert cond` | error if the condition is false |
| `err msg, …`, `display msg, …` | reports an error, prints a message |

In `match`, `=x` matches the literal text `x`, and a bare name captures text.

```asm
iterate <reg,value>, eax,1, ebx,2
	mov	reg,value
end iterate
```

## 7. Macroinstructions

```asm
macro store_pair a*, b:0, rest&
	db a, b
	db rest
end macro

struc point x, y
	.x dd x
	.y dd y
end struc

	store_pair 1,,3,4	; 1, 0, 3, 4
p1	point 10, 20
```

| Notation | Meaning |
|---|---|
| `a*` | required argument |
| `a:value`, `a=value` | default value |
| `a&` | last argument, takes the rest of the line |
| `name?` | case-insensitive name |
| `name!` | executed even inside a skipped block |
| `a#b` | joins names |
| `` `a `` | converts the argument to a string |
| `<…>` | groups text containing commas |
| `struc (label) name` | labeled macro with an explicit label argument |

`local` declares names unique to each call. `esc` passes a line to a nested definition unchanged, and `outscope` runs a line outside the macro's scope. `purge` and `restruc` drop the latest definition of a `macro` and a `struc`. `mvmacro` and `mvstruc` rename them. A macro that uses its own name refers to the previous definition.

`x fix text` replaces a token before the line is processed.

`removecomments`, `retaincomments`, `combinelines` and `isolatelines` control how source lines are preprocessed.

## 8. CALM

A `calminstruction` is a compiled macro: faster, with explicit control flow. The x86 encoder is built on it.

```asm
calminstruction emit_sum a*, b:2
	compute	a, a + b
	check	a > 4
	jyes	large
	emit	1, a
	exit
    large:
	emit	2, a
end calminstruction
```

- **Text:** `arrange match transform stringify assemble`
- **Values:** `compute check publish take taketext local`
- **Output:** `emit load store display err`
- **Flow:** `jyes jno jump call exit`
- **Matchers** (`match name.type, text`): `quoted name number expression area equ macro struc priorequ priormacro priorstruc`
- **From `xcalm.inc`:** `init initsym asm xcall`

## 9. Data and output

| Unit | Define | Reserve |
|---|---|---|
| 1 | `db` | `rb` |
| 2 | `dw`, `du` (wide characters) | `rw` |
| 4 | `dd` | `rd` |
| 6 | `dp`, `df` | `rp`, `rf` |
| 8 | `dq` | `rq` |
| 10 | `dt` | `rt` |
| 16 / 32 / 64 | `ddq` / `dqq` / `ddqq` | `rdq` / `rqq` / `rdqq` |

- `?` reserves a unit, `n dup value` repeats it, and `n dup (a,b)` repeats a list.
- `emit size: value, …` (synonym `dbx`) defines units of any size.
- `df seg:off` and `dp seg:off` define far pointers.
- `file 'name':offset, length` includes binary data.
- Reserved data at the end of the output is not written to the file.

| Directive | Meaning |
|---|---|
| `org address` | changes the address, output continues |
| `section address` | as `org`, also drops trailing reserved data |
| `restartout` | discards the output produced so far |
| `virtual at address` / `end virtual` | area that does not go to the output |
| `virtual as 'ext'` | area written to a separate file with this extension |
| `load x:size from address` | reads generated data |
| `store value:size at address` | changes generated data |
| `align n`, `align n, fill`, `align n \| offset` | alignment |
| `align.assume address, n` | declares the alignment of a relocatable address |

### Anonymous labels

`@@:` is referenced with `@f` (next) and `@b` or `@r` (previous). Ten more independent sets exist: `@0:` to `@9:`, with `@1f`, `@1b` and so on.

## 10. Structures

`macro/struct.inc` is optional and MUST be included explicitly.

```asm
include 'macro/struct.inc'

struct Point
	x dd ?
	y dd 7
ends

struct Point3 Point	; starts with all fields of Point
	z dd ?
ends

a Point 1		; ordered values
b Point3 x:2, z:3	; named values
size = sizeof Point3
```

Fields missing from the values take the defaults from the definition. Inside a structure, `struct … ends` and `union … ends` create nested groups. If `Struct.CheckAlignment` is set to a nonzero value, misaligned fields cause a warning; the `packed` attribute (`struct Name, packed`) disables this for one structure.

## 11. Output formats

| Directive | Result |
|---|---|
| `format binary [as 'ext']` | flat binary, used when no format is given |
| `format ELF64 executable [abi] [at base]` | 64-bit executable |
| `format ELF64 dynamic [abi] [at base]` | 64-bit position-independent image |
| `format ELF executable …`, `format ELF dynamic …` | 32-bit equivalents |
| `format ELFx32 executable …` | x32 ABI executable |

`format` MUST precede all output. ABI 3 is Linux. The default base is `400000h` for ELF64 and ELFx32, and `8048000h` for ELF. ELF64 and ELFx32 select `use64`, ELF selects `use32`.

- `entry address` sets the entry point. By default it is the beginning of the first segment.
- `segment attributes` starts a segment. Flags: `readable writeable executable`. Types: `interpreter dynamic note gnustack gnuehframe gnurelro`; without a type the segment is loadable.
- `RVA address` gives an address relative to the image base.

There are no import macros. Dynamic linking tables have to be written by hand.

```asm
format ELF64 executable 3
entry start

segment readable executable
start:
	mov	eax,1		; sys_write
	mov	edi,1
	lea	rsi,[message]
	mov	edx,message.length
	syscall
	mov	eax,60		; sys_exit
	xor	edi,edi
	syscall

segment readable
message db 'Hello',10
.length = $ - message
```

## 12. x86 encoder

**Modes:** `use16`, `use32`, `use64`.

**Registers:** general purpose 8 to 64 bits up to `r15` (`r8b` and `r8l` are the same register), `cr0`–`cr15`, `dr0`–`dr15`, segment registers, `st0`–`st7`, `mm0`–`mm7`, `xmm`/`ymm`/`zmm` 0–31, `k0`–`k7`, `tmm0`–`tmm7`, `bnd0`–`bnd3`.

**Addressing:** `[base + index*scale + displacement]`, with an optional size before the bracket and a segment prefix inside it. In 64-bit mode a direct address `[label]` is encoded relative to RIP.

**Processor selection.** An instruction outside the selected set is an error.

```asm
use AMD64		; allow only this processor
require SSE2+		; error unless SSE2 or higher is enabled
use everything		; default
```

`require` without `+` demands an exact match. `useavx256` and `useavx512` select the AVX2 and AVX-512F levels.

Presets: `i8086 i186 i286 i386 i486 Pentium PentiumPro PentiumMMX Pentium2 Pentium3 Pentium4 AMD64 SSE4 AVX512 everything`.

**Encoding hints** apply to one instruction, for example `{evex} vaddps xmm1,xmm2,xmm3`. They are preferences and are ignored when they cannot be used.

| Hint | Effect |
|---|---|
| `{vex2}` `{vex3}` `{evex}` | vector prefix |
| `{imm8}` `{imm16}` `{imm32}` `{imm64}` | immediate size |
| `{rm1}`/`{rmdst}`, `{rm2}`/`{rmsrc}` | which operand is encoded as r/m |
| `{sib}` | force a SIB byte |
| `{rip}`, `{norip}`/`{absolute}` | RIP-relative or absolute addressing |

**AVX-512 decorators:** masking `zmm1{k1}{z}`, broadcast `[rax]{1to16}`. Rounding is a separate operand: `vaddps zmm1,zmm2,zmm3,{rn-sae}`.

## 13. Outside the standard

These parts of fasm2 were removed. The names in the first row are still accepted by `format.inc`, but lead to an error.

| Removed | Consequence |
|---|---|
| `format` for PE, PE64, MZ, COFF, MS COFF, MachO, and ELF object files | no `.o` output, so results cannot be passed to a linker |
| `win32*`, `win64*`, `api`, `equates`, `pcount` | no Windows API |
| `proc`, `import`, `export`, `com`, `resource`, `if`, `inline` macros | no `proc`, `invoke`, `fastcall`, `.if`, `.while`, `inline` |
| `encoding/*` | no text recoding |
| `listing*.inc` | no listings |
| Engine sources for DOS, Windows, macOS, libc, 32-bit Linux, and the IDE | the engine runs only on Linux x86-64 |

Instruction sets that are not supported include APX, AVX512-BF16, AVX512-FP16, AVX512-VP2INTERSECT, AVX512-4FMAPS, AMX-FP16, the VEX form of AVX-VNNI, SHA-512, SM4, CMPccXADD, AMD SVM, XOP, FMA4 and SSE4a. Also absent: `clwb wbnoinvd ptwrite pconfig wrmsrns clzero monitorx prefetchwt1 movabs`.

## 14. Known deviations

- `rsqrtpd`, `rsqrtsd`, `rcppd` and `rcpsd` are accepted, although no processor implements them. They MUST NOT be used.
- `{vex3}` on `vpdpbusd` is ignored and the EVEX form is produced.

## Appendix A. Instruction reference

The list is generated from the package sources, and each name was checked to be recognized by the engine. It is not a check of every operand combination. Repeat, lock, segment and similar prefixes are included.

### Base, system and miscellaneous (393)

Source: `include/x86-2.inc`

```
aaa aad aam aas adc adcx add adox and arpl bound bsf bsr bswap bt btc btr bts call cbw cdq cdqe
clac clc cld cldemote clflushopt cli clts cmc cmova cmovae cmovb cmovbe cmovc cmove cmovg cmovge
cmovl cmovle cmovna cmovnae cmovnb cmovnbe cmovnc cmovne cmovng cmovnge cmovnl cmovnle cmovno
cmovnp cmovns cmovnz cmovo cmovp cmovpe cmovpo cmovs cmovz cmp cmps cmpsb cmpsd cmpsq cmpsw
cmpxchg cmpxchg16b cmpxchg8b cpuid cqo cs cwd cwde daa das dec div ds encls enclu enqcmd enqcmds
enter es fcmovb fcmovbe fcmove fcmovnb fcmovnbe fcmovne fcmovnu fcmovu fcomi fcomip fs fucomi
fucomip fxrstor64 fxsave64 getsec gs hlt hreset ibts icebp idiv imul in inc ins insb insd insw
int int1 int3 into invd invlpg invpcid iret iretd iretq iretw ja jae jb jbe jc jcxz je jecxz jg
jge jl jle jmp jna jnae jnb jnbe jnc jne jng jnge jnl jnle jno jnp jns jnz jo jp jpe jpo jrcxz
js jz lahf lar lds lea leave les lfs lgdt lgs lidt lldt lmsw loadall lock lods lodsb lodsd lodsq
lodsw loop loopd loope looped loopeq loopew loopne loopned loopneq loopnew loopnz loopnzd
loopnzq loopnzw loopq loopw loopz loopzd loopzq loopzw lsl lss ltr monitor mov movbe movdir64b
movdiri movs movsb movsd movsq movsw movsx movsxd movzx mul mwait neg nop not or out outs outsb
outsd outsw pause pop popa popad popaw popd popf popfd popfq popfw popq popw push pusha pushad
pushaw pushd pushf pushfd pushfq pushfw pushq pushw rcl rcr rdfsbase rdgsbase rdmsr rdmsrq rdpid
rdpkru rdpmc rdrand rdseed rdtsc rdtscp rep repe repne repnz repz ret retd retf retfd retfq
retfw retn retnd retnq retnw retq retw rol ror rsm sahf sal salc sar sbb scas scasb scasd scasq
scasw serialize seta setae setalc setb setbe setc sete setg setge setl setle setna setnae setnb
setnbe setnc setne setng setnge setnl setnle setno setnp setns setnz seto setp setpe setpo sets
setz sgdt shl shld shr shrd sidt sldt smsw ss stac stc std sti stos stosb stosd stosq stosw str
sub swapgs syscall sysenter sysexit sysexitq sysret sysretq test tpause ud0 ud1 ud2 umonitor
umwait verr verw wbinvd wrfsbase wrgsbase wrmsr wrmsrq wrpkru xabort xacquire xadd xbegin xbts
xchg xend xgetbv xlat xlatb xor xrelease xresldtrk xrstor xrstor64 xrstors xrstors64 xsave
xsave64 xsavec xsavec64 xsaveopt xsaveopt64 xsaves xsaves64 xsetbv xsusldtrk xtest
```

### x87 FPU (100)

Source: `include/iset/fpu.inc`

```
f2xm1 fabs fadd faddp fbld fbstp fchs fclex fcom fcomp fcompp fcos fdecstp fdisi fdiv fdivp
fdivr fdivrp feni ffree ffreep fiadd ficom ficomp fidiv fidivr fild fimul fincstp finit fist
fistp fisttp fisub fisubr fld fld1 fldcw fldenv fldenvd fldenvw fldl2e fldl2t fldlg2 fldln2
fldpi fldz fmul fmulp fnclex fndisi fneni fninit fnop fnsave fnsaved fnsavew fnstcw fnstenv
fnstenvd fnstenvw fnstsw fpatan fprem fprem1 fptan frndint frstor frstord frstorw fsave fsaved
fsavew fscale fsetpm fsin fsincos fsqrt fst fstcw fstenv fstenvd fstenvw fstp fstsw fsub fsubp
fsubr fsubrp ftst fucom fucomp fucompp fwait fxam fxch fxtract fyl2x fyl2xp1 wait
```

### MMX (47)

Source: `include/iset/mmx.inc`

```
emms movd movq packssdw packsswb packuswb paddb paddd paddsb paddsw paddusb paddusw paddw pand
pandn pcmpeqb pcmpeqd pcmpeqw pcmpgtb pcmpgtd pcmpgtw pmaddwd pmulhw pmullw por pslld psllq
psllw psrad psraw psrld psrlq psrlw psubb psubd psubsb psubsw psubusb psubusw psubw punpckhbw
punpckhdq punpckhwd punpcklbw punpckldq punpcklwd pxor
```

### 3DNow! (22)

Source: `include/iset/3dnow.inc`

```
femms pavgusb pf2id pfacc pfadd pfcmpeq pfcmpge pfcmpgt pfmax pfmin pfmul pfrcp pfrcpit2
pfrsqit1 pfrsqrt pfsub pfsubr pi2fd pi2fw pmulhrw prefetch prefetchw
```

### SSE (83)

Source: `include/iset/sse.inc`

```
addps addss andnps andps cmpeqps cmpeqss cmpleps cmpless cmpltps cmpltss cmpneqps cmpneqss
cmpnleps cmpnless cmpnltps cmpnltss cmpordps cmpordss cmpps cmpss cmpunordps cmpunordss comiss
cvtpi2ps cvtps2pi cvtsi2ss cvtss2si cvttps2pi cvttss2si divps divss fxrstor fxsave ldmxcsr
maskmovq maxps maxss minps minss movaps movhlps movhps movlhps movlps movmskps movntps movntq
movss movups mulps mulss orps pavgb pavgw pextrw pinsrw pmaxsw pmaxub pminsw pminub pmovmskb
pmulhuw prefetchnta prefetcht0 prefetcht1 prefetcht2 psadbw pshufw rcpps rcpss rsqrtps rsqrtss
sfence shufps sqrtps sqrtss stmxcsr subps subss ucomiss unpckhps unpcklps xorps
```

### SSE2 (93)

Source: `include/iset/sse2.inc`

```
addpd addsd andnpd andpd clflush cmpeqpd cmpeqsd cmplepd cmplesd cmpltpd cmpltsd cmpneqpd
cmpneqsd cmpnlepd cmpnlesd cmpnltpd cmpnltsd cmpordpd cmpordsd cmppd cmpsd cmpunordpd cmpunordsd
comisd cvtdq2pd cvtdq2ps cvtpd2dq cvtpd2pi cvtpd2ps cvtpi2pd cvtps2dq cvtps2pd cvtsd2si cvtsd2ss
cvtsi2sd cvtss2sd cvttpd2dq cvttpd2pi cvttps2dq cvttsd2si divpd divsd lfence maskmovdqu maxpd
maxsd mfence minpd minsd movapd movd movdq2q movdqa movdqu movhpd movlpd movmskpd movntdq movnti
movntpd movq movq2dq movsd movupd mulpd mulsd orpd paddq pextrw pinsrw pmovmskb pmuludq pshufd
pshufhw pshuflw pslldq psrldq psubq punpckhqdq punpcklqdq rcppd rcpsd rsqrtpd rsqrtsd shufpd
sqrtpd sqrtsd subpd subsd ucomisd unpckhpd unpcklpd xorpd
```

### SSE3, SSSE3 (27)

Source: `include/iset/sse3.inc`

```
addsubpd addsubps fisttp haddpd haddps hsubpd hsubps lddqu movddup movshdup movsldup pabsb pabsd
pabsw palignr phaddd phaddsw phaddw phsubd phsubsw phsubw pmaddubsw pmulhrsw pshufb psignb
psignd psignw
```

### SSE4, CRC32, POPCNT (60)

Source: `include/iset/sse4.inc`

```
blendpd blendps blendvpd blendvps crc32 dppd dpps extractps insertps movntdqa mpsadbw packusdw
pblendvb pblendw pcmpeqq pcmpestri pcmpestrm pcmpgtq pcmpistri pcmpistrm pextrb pextrd pextrq
pextrw phminposuw pinsrb pinsrd pinsrq pmaxsb pmaxsd pmaxud pmaxuw pminsb pminsd pminud pminuw
pmovsxbd pmovsxbq pmovsxbw pmovsxdq pmovsxwd pmovsxwq pmovzxbd pmovzxbq pmovzxbw pmovzxdq
pmovzxwd pmovzxwq pmuldq pmulld popcnt ptest roundpd roundps roundsd roundss vpcmpestri
vpcmpestrm vpcmpistri vpcmpistrm
```

### AVX, AVX2, FMA, F16C, AVX-512 (764)

Source: `include/iset/avx.inc`

```
kaddb kaddd kaddq kaddw kandb kandd kandnb kandnd kandnq kandnw kandq kandw kmovb kmovd kmovq
kmovw knotb knotd knotq knotw korb kord korq kortestb kortestd kortestq kortestw korw kshiftlb
kshiftld kshiftlq kshiftlw kshiftrb kshiftrd kshiftrq kshiftrw ktestb ktestd ktestq ktestw
kunpckbw kunpckdq kunpckwd kxnorb kxnord kxnorq kxnorw kxorb kxord kxorq kxorw vaddpd vaddps
vaddsd vaddss vaddsubpd vaddsubps valignd valignq vandnpd vandnps vandpd vandps vblendmpd
vblendmps vblendpd vblendps vblendvpd vblendvps vbroadcastf128 vbroadcastf32x2 vbroadcastf32x4
vbroadcastf32x8 vbroadcastf64x2 vbroadcastf64x4 vbroadcasti128 vbroadcasti32x2 vbroadcasti32x4
vbroadcasti32x8 vbroadcasti64x2 vbroadcasti64x4 vbroadcastsd vbroadcastss vcmpeq_ospd
vcmpeq_osps vcmpeq_ossd vcmpeq_osss vcmpeq_uqpd vcmpeq_uqps vcmpeq_uqsd vcmpeq_uqss vcmpeq_uspd
vcmpeq_usps vcmpeq_ussd vcmpeq_usss vcmpeqpd vcmpeqps vcmpeqsd vcmpeqss vcmpfalse_ospd
vcmpfalse_osps vcmpfalse_ossd vcmpfalse_osss vcmpfalsepd vcmpfalseps vcmpfalsesd vcmpfalsess
vcmpge_oqpd vcmpge_oqps vcmpge_oqsd vcmpge_oqss vcmpgepd vcmpgeps vcmpgesd vcmpgess vcmpgt_oqpd
vcmpgt_oqps vcmpgt_oqsd vcmpgt_oqss vcmpgtpd vcmpgtps vcmpgtsd vcmpgtss vcmple_oqpd vcmple_oqps
vcmple_oqsd vcmple_oqss vcmplepd vcmpleps vcmplesd vcmpless vcmplt_oqpd vcmplt_oqps vcmplt_oqsd
vcmplt_oqss vcmpltpd vcmpltps vcmpltsd vcmpltss vcmpneq_ospd vcmpneq_osps vcmpneq_ossd
vcmpneq_osss vcmpneq_qqpd vcmpneq_qqps vcmpneq_qqsd vcmpneq_qqss vcmpneq_uspd vcmpneq_usps
vcmpneq_ussd vcmpneq_usss vcmpneqpd vcmpneqps vcmpneqsd vcmpneqss vcmpnge_uqpd vcmpnge_uqps
vcmpnge_uqsd vcmpnge_uqss vcmpngepd vcmpngeps vcmpngesd vcmpngess vcmpngt_uqpd vcmpngt_uqps
vcmpngt_uqsd vcmpngt_uqss vcmpngtpd vcmpngtps vcmpngtsd vcmpngtss vcmpnle_uqpd vcmpnle_uqps
vcmpnle_uqsd vcmpnle_uqss vcmpnlepd vcmpnleps vcmpnlesd vcmpnless vcmpnlt_uqpd vcmpnlt_uqps
vcmpnlt_uqsd vcmpnlt_uqss vcmpnltpd vcmpnltps vcmpnltsd vcmpnltss vcmpord_spd vcmpord_sps
vcmpord_ssd vcmpord_sss vcmpordpd vcmpordps vcmpordsd vcmpordss vcmppd vcmpps vcmpsd vcmpss
vcmptrue_uspd vcmptrue_usps vcmptrue_ussd vcmptrue_usss vcmptruepd vcmptrueps vcmptruesd
vcmptruess vcmpunord_spd vcmpunord_sps vcmpunord_ssd vcmpunord_sss vcmpunordpd vcmpunordps
vcmpunordsd vcmpunordss vcomisd vcomiss vcompresspd vcompressps vcvtdq2pd vcvtdq2ps vcvtpd2dq
vcvtpd2ps vcvtpd2qq vcvtpd2udq vcvtpd2uqq vcvtph2ps vcvtps2dq vcvtps2pd vcvtps2ph vcvtps2qq
vcvtps2udq vcvtps2uqq vcvtqq2pd vcvtqq2ps vcvtsd2si vcvtsd2ss vcvtsd2usi vcvtsi2sd vcvtsi2ss
vcvtss2sd vcvtss2si vcvtss2usi vcvttpd2dq vcvttpd2qq vcvttpd2udq vcvttpd2uqq vcvttps2dq
vcvttps2qq vcvttps2udq vcvttps2uqq vcvttsd2si vcvttsd2usi vcvttss2si vcvttss2usi vcvtudq2pd
vcvtudq2ps vcvtuqq2pd vcvtuqq2ps vcvtusi2sd vcvtusi2ss vdbpsadbw vdivpd vdivps vdivsd vdivss
vdppd vdpps vexp2pd vexp2ps vexpandpd vexpandps vextractf128 vextractf32x4 vextractf32x8
vextractf64x2 vextractf64x4 vextracti128 vextracti32x4 vextracti32x8 vextracti64x2 vextracti64x4
vextractps vfixupimmpd vfixupimmps vfixupimmsd vfixupimmss vfmadd132pd vfmadd132ps vfmadd132sd
vfmadd132ss vfmadd213pd vfmadd213ps vfmadd213sd vfmadd213ss vfmadd231pd vfmadd231ps vfmadd231sd
vfmadd231ss vfmaddsub132pd vfmaddsub132ps vfmaddsub213pd vfmaddsub213ps vfmaddsub231pd
vfmaddsub231ps vfmsub132pd vfmsub132ps vfmsub132sd vfmsub132ss vfmsub213pd vfmsub213ps
vfmsub213sd vfmsub213ss vfmsub231pd vfmsub231ps vfmsub231sd vfmsub231ss vfmsubadd132pd
vfmsubadd132ps vfmsubadd213pd vfmsubadd213ps vfmsubadd231pd vfmsubadd231ps vfnmadd132pd
vfnmadd132ps vfnmadd132sd vfnmadd132ss vfnmadd213pd vfnmadd213ps vfnmadd213sd vfnmadd213ss
vfnmadd231pd vfnmadd231ps vfnmadd231sd vfnmadd231ss vfnmsub132pd vfnmsub132ps vfnmsub132sd
vfnmsub132ss vfnmsub213pd vfnmsub213ps vfnmsub213sd vfnmsub213ss vfnmsub231pd vfnmsub231ps
vfnmsub231sd vfnmsub231ss vfpclasspd vfpclassps vfpclasssd vfpclassss vgatherdpd vgatherdps
vgatherpf0dpd vgatherpf0dps vgatherpf0qpd vgatherpf0qps vgatherpf1dpd vgatherpf1dps
vgatherpf1qpd vgatherpf1qps vgatherqpd vgatherqps vgetexppd vgetexpps vgetexpsd vgetexpss
vgetmantpd vgetmantps vgetmantsd vgetmantss vhaddpd vhaddps vhsubpd vhsubps vinsertf128
vinsertf32x4 vinsertf32x8 vinsertf64x2 vinsertf64x4 vinserti128 vinserti32x4 vinserti32x8
vinserti64x2 vinserti64x4 vinsertps vlddqu vldmxcsr vmaskmovdqu vmaskmovpd vmaskmovps vmaxpd
vmaxps vmaxsd vmaxss vminpd vminps vminsd vminss vmovapd vmovaps vmovd vmovddup vmovdqa
vmovdqa32 vmovdqa64 vmovdqu vmovdqu16 vmovdqu32 vmovdqu64 vmovdqu8 vmovhlps vmovhpd vmovhps
vmovlhps vmovlpd vmovlps vmovmskpd vmovmskps vmovntdq vmovntdqa vmovntpd vmovntps vmovq vmovsd
vmovshdup vmovsldup vmovss vmovupd vmovups vmpsadbw vmulpd vmulps vmulsd vmulss vorpd vorps
vp4dpwssd vp4dpwssds vpabsb vpabsd vpabsq vpabsw vpackssdw vpacksswb vpackusdw vpackuswb vpaddb
vpaddd vpaddq vpaddsb vpaddsw vpaddusb vpaddusw vpaddw vpalignr vpand vpandd vpandn vpandnd
vpandnq vpandq vpavgb vpavgw vpblendd vpblendmb vpblendmd vpblendmq vpblendmw vpblendvb vpblendw
vpbroadcastb vpbroadcastd vpbroadcastmb2q vpbroadcastmw2d vpbroadcastq vpbroadcastw vpcmpb
vpcmpd vpcmpeqb vpcmpeqd vpcmpeqq vpcmpeqw vpcmpgtb vpcmpgtd vpcmpgtq vpcmpgtw vpcmpq vpcmpub
vpcmpud vpcmpuq vpcmpuw vpcmpw vpcompressd vpcompressq vpconflictd vpconflictq vpdpbusd
vpdpbusds vpdpwssd vpdpwssds vperm2f128 vperm2i128 vpermd vpermi2d vpermi2q vpermi2w vpermilpd
vpermilps vpermpd vpermps vpermq vpermt2d vpermt2q vpermt2w vpermw vpexpandd vpexpandq vpextrb
vpextrd vpextrq vpextrw vpgatherdd vpgatherdq vpgatherqd vpgatherqq vphaddd vphaddsw vphaddw
vphsubd vphsubsw vphsubw vpinsrb vpinsrd vpinsrq vpinsrw vplzcntd vplzcntq vpmadd52huq
vpmadd52luq vpmaddubsw vpmaddwd vpmaskmovd vpmaskmovq vpmaxsb vpmaxsd vpmaxsq vpmaxsw vpmaxub
vpmaxud vpmaxuq vpmaxuw vpminsb vpminsd vpminsq vpminsw vpminub vpminud vpminuq vpminuw vpmovb2m
vpmovd2m vpmovdb vpmovdw vpmovm2b vpmovm2d vpmovm2q vpmovm2w vpmovmskb vpmovq2m vpmovqb vpmovqd
vpmovqw vpmovsdb vpmovsdw vpmovsqb vpmovsqd vpmovsqw vpmovswb vpmovsxbd vpmovsxbq vpmovsxbw
vpmovsxdq vpmovsxwd vpmovsxwq vpmovusdb vpmovusdw vpmovusqb vpmovusqd vpmovusqw vpmovuswb
vpmovw2m vpmovwb vpmovzxbd vpmovzxbq vpmovzxbw vpmovzxdq vpmovzxwd vpmovzxwq vpmuldq vpmulhrsw
vpmulhuw vpmulhw vpmulld vpmullq vpmullw vpmuludq vpopcntb vpopcntd vpopcntq vpopcntw vpor vpord
vporq vprold vprolq vprolvd vprolvq vprord vprorq vprorvd vprorvq vpsadbw vpscatterdd
vpscatterdq vpscatterqd vpscatterqq vpshufb vpshufbitqmb vpshufd vpshufhw vpshuflw vpsignb
vpsignd vpsignw vpslld vpslldq vpsllq vpsllvd vpsllvq vpsllvw vpsllw vpsrad vpsraq vpsravd
vpsravq vpsravw vpsraw vpsrld vpsrldq vpsrlq vpsrlvd vpsrlvq vpsrlvw vpsrlw vpsubb vpsubd vpsubq
vpsubsb vpsubsw vpsubusb vpsubusw vpsubw vpternlogd vpternlogq vptest vptestmb vptestmd vptestmq
vptestmw vptestnmb vptestnmd vptestnmq vptestnmw vpunpckhbw vpunpckhdq vpunpckhqdq vpunpckhwd
vpunpcklbw vpunpckldq vpunpcklqdq vpunpcklwd vpxor vpxord vpxorq vrangepd vrangeps vrangesd
vrangess vrcp14pd vrcp14ps vrcp14sd vrcp14ss vrcp28pd vrcp28ps vrcp28sd vrcp28ss vrcpps vrcpss
vreducepd vreduceps vreducesd vreducess vrndscalepd vrndscaleps vrndscalesd vrndscaless vroundpd
vroundps vroundsd vroundss vrsqrt14pd vrsqrt14ps vrsqrt14sd vrsqrt14ss vrsqrt28pd vrsqrt28ps
vrsqrt28sd vrsqrt28ss vrsqrtps vrsqrtss vscalefpd vscalefps vscalefsd vscalefss vscatterdpd
vscatterdps vscatterpf0dpd vscatterpf0dps vscatterpf0qpd vscatterpf0qps vscatterpf1dpd
vscatterpf1dps vscatterpf1qpd vscatterpf1qps vscatterqpd vscatterqps vshuff32x4 vshuff64x2
vshufi32x4 vshufi64x2 vshufpd vshufps vsqrtpd vsqrtps vsqrtsd vsqrtss vstmxcsr vsubpd vsubps
vsubsd vsubss vtestpd vtestps vucomisd vucomiss vunpckhpd vunpckhps vunpcklpd vunpcklps vxorpd
vxorps vzeroall vzeroupper
```

### BMI, LZCNT, AVX512-VBMI, AVX512-VBMI2 (35)

Source: `include/iset/bmi.inc`

```
andn bextr blsi blsmsk blsr bzhi lzcnt mulx pdep pext rorx sarx shlx shrx tzcnt vpcompressb
vpcompressw vpermb vpermi2b vpermt2b vpexpandb vpexpandw vpmultishiftqb vpshldd vpshldq vpshldvd
vpshldvq vpshldvw vpshldw vpshrdd vpshrdq vpshrdvd vpshrdvq vpshrdvw vpshrdw
```

### AES, VAES (12)

Source: `include/iset/aes.inc`

```
aesdec aesdeclast aesenc aesenclast aesimc aeskeygenassist vaesdec vaesdeclast vaesenc
vaesenclast vaesimc vaeskeygenassist
```

### PCLMULQDQ (2)

Source: `include/iset/pclmulqdq.inc`

```
pclmulqdq vpclmulqdq
```

### SHA (7)

Source: `include/iset/sha.inc`

```
sha1msg1 sha1msg2 sha1nexte sha1rnds4 sha256msg1 sha256msg2 sha256rnds2
```

### GFNI (6)

Source: `include/iset/gfni.inc`

```
gf2p8affineinvqb gf2p8affineqb gf2p8mulb vgf2p8affineinvqb vgf2p8affineqb vgf2p8mulb
```

### Key Locker (11)

Source: `include/iset/kl.inc`

```
aesdec128kl aesdec256kl aesdecwide128kl aesdecwide256kl aesenc128kl aesenc256kl aesencwide128kl
aesencwide256kl encodekey128 encodekey256 loadiwkey
```

### AMX (12)

Source: `include/iset/amx.inc`

```
ldtilecfg sttilecfg tdpbf16ps tdpbssd tdpbsud tdpbusd tdpbuud tileloadd tileloaddt1 tilerelease
tilestored tilezero
```

### VMX (12)

Source: `include/iset/vmx.inc`

```
invept invvpid vmcall vmclear vmlaunch vmptrld vmptrst vmread vmresume vmwrite vmxoff vmxon
```

### CET (14)

Source: `include/iset/cet.inc`

```
clrssbsy endbr32 endbr64 incsspd incsspq rdsspd rdsspq rstorssp saveprevssp setssbsy wrssd wrssq
wrussd wrussq
```

### UINTR (5)

Source: `include/iset/uintr.inc`

```
clui senduipi stui testui uiret
```

### MPX (8)

Source: `include/iset/mpx.inc`

```
bnd bndcl bndcn bndcu bndldx bndmk bndmov bndstx
```


# Fasm2 in use

## 1. General operand rules

- The first operand is the destination, the second is the source: `mov destination, source`.
- `[address]` is the content of memory. A label name without brackets is its address, that is, a number.
- Operand sizes must match, otherwise the error is `operand sizes do not match`.
- If the size cannot be determined from a register, it is given explicitly: `byte` (1), `word` (2), `dword` (4), `qword` (8). Otherwise the error is `operand size not specified`.
- None of the instructions below accepts two memory operands at once.
- In 64-bit mode an immediate value is a signed 32-bit value. The exception is `mov` to a 64-bit general register, which accepts 64 bits [M 2.1.19].
- In 64-bit mode `[label]` addresses are automatically encoded relative to RIP [M 2.1.19].

### Flags

| Flag | When it is set [M 2.1.3] |
|---|---|
| `CF` | carry or borrow in an unsigned operation |
| `ZF` | all bits of the result are zero |
| `SF` | equal to the sign bit of the result |
| `OF` | the signed result does not fit in the destination |
| `PF` | the low 8 bits of the result contain an even number of ones |

## 2. Data movement

### `mov` – copy [M 2.1.1]

Copies the source to the destination. The source does not change. Flags are not affected [CPU/OS].

Allowed: register ← register, register ← memory, memory ← register, register or memory ← immediate. Memory to memory is not possible.

```asm
mov rax, rbx            ; register to register
mov rax, 60             ; immediate to register
mov rsi, msg            ; address of the label msg
mov rax, [rbx + 8]      ; memory to register
mov qword [rbx], 5      ; immediate to memory, size is required
```

**In plang:** `=`, `let`, argument passing, `return a, b`.

### `movzx` – copy with zero extension [M 2.1.2]

Copies a smaller value into a larger register and fills the upper bits with zeros. The source is a register or memory (byte or word), the destination must be a register. In 64-bit mode the destination can be 64-bit [M 2.1.19].

```asm
movzx rax, byte [rbx + rbp]
```

A memory source needs an explicit size: `movzx rax, [rbx]` is an error.

**In plang:** copying a byte from memory to memory through `rax`/`al`.

## 3. Stack

### `push` – put on the stack [M 2.1.1]

Decrements the stack pointer and writes the operand to the top of the stack. The operand is a register, memory or an immediate value. In 64-bit mode the default size is 64 bits, and 32-bit operands are not allowed [M 2.1.19].

### `pop` – take from the stack [M 2.1.1]

Copies the top of the stack to the destination and increments the stack pointer. The destination is a register or memory.

```asm
push rbx
push rbp
; ...
pop rbp                 ; in reverse order
pop rbx
```

**In plang:** saving `rbx, rbp, r12–r15` in functions with arguments.

## 4. Arithmetic

### `add` – addition [M 2.1.3]

`destination = destination + source`. Updates `CF ZF SF OF PF`. The destination is a register or memory; the source is a register, an immediate value, or memory if the destination is a register.

```asm
add rax, 8
add qword [rbx], 3
```

**In plang:** `+`, `+=`, the condition `if a + b > c`.

### `sub` – subtraction [M 2.1.3]

`destination = destination − source`. Operands and flags are the same as for `add`; `CF` is set when a borrow is required.

**In plang:** `-`, `-=`, the condition `if a - b > c`.

### `imul` – signed multiplication [M 2.1.3]

The instruction has three forms; the transpiler uses the second.

| Form | Action |
|---|---|
| `imul r/m` | accumulator × operand, double-length result |
| `imul reg, src` | `reg = reg × src` |
| `imul reg, src, imm` | `reg = src × imm` |

In the second and third forms the destination must be a register, and the result is truncated to the operand size. The lower half of the product is the same for signed and unsigned numbers, so these forms also work for unsigned operands. `CF` and `OF` are set if the result did not fit.

```asm
imul r8, rbp
imul r8, 10
```

**In plang:** `*`, `*=`.

### `idiv` – signed division [M 2.1.3]

Divides the double-length accumulator by the operand. The operand is a register or memory, not an immediate value.

| 64-bit form | Register |
|---|---|
| dividend | `rdx:rax` |
| quotient | `rax` |
| remainder | `rdx` |

```asm
mov rax, 7
xor rdx, rdx            ; upper half of the dividend
mov rcx, 2
idiv rcx                ; rax = 3, rdx = 1
```

Division by zero, or a quotient that does not fit in `rax`, raises an exception [CPU/OS].

**In plang:** `/` takes `rax`, `%` takes `rdx`.

> For a negative dividend, `rdx` must be filled with the sign, which is what `cqo` does [M 2.1.19]. The transpiler clears `rdx` instead, so dividing negative numbers gives a wrong result.

### `inc` and `dec` – add and subtract one [M 2.1.3]

The operand is a register or memory. They update `ZF SF OF PF` but **do not affect `CF`**, unlike `add` and `sub`.

```asm
inc r8
inc qword [rbx]         ; size is required for memory
```

**In plang:** `x++`, `x--`; `inc` is also used in `for` and in string length counting.

## 5. Logic and shifts

### `and`, `or`, `xor` – bitwise operations [M 2.1.5]

| Instruction | A result bit is 1 if |
|---|---|
| `and` | both bits are 1 |
| `or` | at least one bit is 1 |
| `xor` | the bits differ |

The result is written to the destination. They update `SF ZF PF`; `CF` and `OF` are cleared [CPU/OS]. Operands are the same as for `add`.

```asm
and rax, r9
xor r8, r8              ; clears the register
```

**In plang:** `& | ^`, `&= |= ^=`; `xor` also clears `rdx` and the counter.

### `shl` and `shr` – logical shifts [M 2.1.5]

`shl` shifts the destination left, `shr` shifts it right. Vacated bits are filled with zeros, and the last bit shifted out goes to `CF`. The destination is a register or memory.

The bit count is **an immediate value or the `cl` register**. No other register is allowed: `shl rax, r9` gives the error `invalid operand size`.

```asm
shl r8, 2               ; r8 × 4
shr r8, 2               ; unsigned division by 4
```

`sar` exists for signed right shifts; the transpiler does not use it.

**In plang:** `<<`, `>>`.

## 6. Comparison

### `cmp` – comparison by subtraction [M 2.1.3]

Computes `first − second` and updates the flags like `sub`, but does not change the operands. Operands are the same as for `sub`, so an immediate value cannot come first: `cmp 5, rax` is an error.

**In plang:** conditions in `if`, `for` and `match`, and the search for the end of a string.

### `test` – bitwise AND check [M 2.1.5]

Performs `and`, updates only the flags and leaves the destination unchanged. `test rax, rax` sets `ZF` if `rax` is zero.

**In plang:** `if x` without a comparison operator.

## 7. Jumps and calls

### `jmp` – unconditional jump [M 2.1.6]

Transfers control to an address given by a label, a register or memory. For a direct jump the assembler picks the short form itself when the target is close enough [M 1.2.5].

**In plang:** `loop`, `for`, `break`, `continue`, `else`, leaving a `match` or a function.

### Conditional jumps [M 2.1.6, table 2.1]

They jump if the flag condition holds; otherwise execution continues with the next instruction. Only a direct address is allowed. They usually come right after `cmp` or `test`.

| Instruction | Condition | Meaning after `cmp a, b` |
|---|---|---|
| `je` | `ZF = 1` | `a == b` |
| `jne` | `ZF = 0` | `a != b` |
| `jl` | `SF xor OF = 1` | `a < b` |
| `jge` | `SF xor OF = 0` | `a >= b` |
| `jle` | `(SF xor OF) or ZF = 1` | `a <= b` |
| `jg` | `(SF xor OF) or ZF = 0` | `a > b` |
| `jz` | `ZF = 1` | synonym of `je` |
| `jnz` | `ZF = 0` | synonym of `jne` |

`jl jge jle jg` compare **signed** numbers. For unsigned numbers fasm has `jb jae jbe ja`; the transpiler does not use them, so `u64` values are also compared as signed.

```asm
cmp rbx, 1
jle .else               ; the condition if a > 1, inverted
```

### `call` – procedure call [M 2.1.6]

Saves the address of the next instruction on the stack and transfers control to the operand address. Operands are the same as for `jmp`, but there is no short form. The instruction does not define how arguments are passed; that is a plang convention.

### `ret` – return from a procedure [M 2.1.6]

Takes the address saved by `call` from the stack and jumps to it. An optional immediate operand is additionally added to the stack pointer; the transpiler does not use it.

Every `push` must be balanced by a `pop` before `ret` is reached.

### `syscall` – system call [M 2.1.19]

Has no operands. The manual describes it as similar to `sysenter`, but for long mode. In other modes fasm2 reports an error.

Linux x86-64 convention [CPU/OS]:

| Purpose | Register |
|---|---|
| call number | `rax` |
| arguments 1–6 | `rdi`, `rsi`, `rdx`, `r10`, `r8`, `r9` |
| result | `rax`, from −4095 to −1 on error |
| overwritten | `rcx`, `r11` |

```asm
mov rax, 60             ; exit
mov rdi, 0
syscall
```

**In plang:** `os.*`, `panic`.

## 8. Directives

Directives are executed by the assembler. They do not produce processor code.

### File format [M 2.4.4]

| Directive | Action |
|---|---|
| `format ELF64 executable 3` | ELF executable for x86-64; `3` marks it for Linux; enables 64-bit code |
| `entry _start` | program entry point |
| `segment readable writeable` | segment with read and write access: data |
| `segment readable executable` | segment with read and execute access: code |

The origin of a regular segment is aligned to a page, 4096 bytes. In fasm2 these directives are macros from `format.inc` and `format/elfexe.inc`.

### Data [G 6]

| Size, bytes | Define | Reserve |
|---|---|---|
| 1 | `db` | `rb` |
| 2 | `dw` | `rw` |
| 4 | `dd` | `rd` |
| 8 | `dq` | `rq` |

- Values are separated with commas; the byte order is little-endian.
- A string in `db` is written byte by byte. A terminating zero byte is **not added**.
- `N dup (value)` repeats the value `N` times.
- `?` reserves one unit without a value. Reserved data at the end of the output does not increase the file size.
- A name before the directive becomes a label with the size of the data unit.

```asm
msg db 'Hi', 10         ; 3 bytes
arr dq 4 dup(7)         ; 32 bytes
buf rb 16               ; 16 bytes without a value
```

### Symbols

| Form | Action | Section |
|---|---|---|
| `name:` | label equal to the current address; defined only once | [G 2, 3] |
| `.name:` | label in the namespace of the last regular label | [G 2] |
| `name = expression` | numeric variable; may be redefined | [G 3] |
| `define name text` | symbolic value: text is substituted, not a number | [G 10] |
| `$` | current address | [G 13] |

```asm
msg db 'Hi', 10
msg_len = $ - msg       ; 3
```

`$ - msg` counts all bytes from `msg` up to this line, so it must come immediately after the data.

### Structures [G 9]

`struc Name` … `end struc` defines a labeled macroinstruction. It outputs nothing by itself; the data appears when it is used as `label Name`. Inside it, names starting with a dot belong to that label, and `label .` defines the label itself.

```asm
struc Point
    label .
    .x dq ?
    .y dq ?
end struc

p Point                 ; defines p, p.x and p.y
```

Without `label .` the name `p` would stay undefined: only `p.x` and `p.y` would exist.

### Including files [G 14]

`include 'file'` reads and processes another file, then continues with the current one. The file is searched for in the directory of the current file, then in the directory where assembly was started, then in the `;`-separated list of paths in the `INCLUDE` variable.

### Comments

`;` starts a comment that runs to the end of the line [G 1].

## 9. Summary

| Group | Instructions | Count |
|---|---|---|
| Data movement and stack | `mov movzx push pop` | 4 |
| Arithmetic | `add sub imul idiv inc dec` | 6 |
| Logic and shifts | `and or xor shl shr` | 5 |
| Comparison | `cmp test` | 2 |
| Jumps | `jmp je jne jl jle jg jge jz jnz` | 9 |
| Calls | `call ret syscall` | 3 |
| **Total** | | **29** |

All 29 are defined in `include/x86-2.inc`.


# Transpilation

## 0. Status and conventions

- **MUST**, **MUST NOT** and **MAY** state requirements on source programs.
- Sections 1–15 define the language. A change to the output described there is a change to this standard.
- Section 16 lists known deviations: forms that look valid but give wrong or unusable output. They are **not** guaranteed behavior, and programs MUST NOT rely on them. The text refers to them as **[D1]**, **[D2]** and so on.
- The transpiler does not validate programs. A line it does not recognize is passed on to fasm2, so most mistakes surface as assembler errors.

Each example shows plang source followed by its output. Unless an example contains its own function, its statements stand inside this one:

```rust
fn f(a: i64, b: i64) {      // a is held in rbx, b in rbp
    ...
}
```

## 1. Compilation model

```
plang input.p        →  input.asm    (next to the source)
fasmg input.asm      →  executable
```

The transpiler takes exactly one argument, a file with the `.p` extension. fasm2 needs `fasm2.inc` to be included first (see `standard.draft.md`, Reduced fasm2, section 2).

The output always has this order:

| Part | Content |
|---|---|
| 1 | `include` lines from `use` of files that are not `.p` |
| 2 | `format ELF64 executable 3` |
| 3 | `struc` blocks, one per struct |
| 4 | `segment readable writeable` with everything written outside functions, then the static instances (section 13.3) |
| 5 | `segment readable executable` with all functions, then the constructors that are used |

Segments without content are omitted. Functions appear in source order, followed by the methods from `impl` blocks.

Source is processed **line by line**. Functions and data labels MAY be used before they are defined. Structs MUST be defined, or brought in with `use`, before the first line that names them as a type.

## 2. Lexical rules

| Element | Rule |
|---|---|
| Statement | exactly one per line; it cannot continue on the next line |
| Comment | `//` to the end of the line; becomes `;`. `//` inside quotes is text. Comments on control flow lines are dropped. A comment MUST NOT follow a compound assignment, `++`, `--` or `panic` on the same line [D23] |
| Semicolon | optional at the end of a line, removed |
| Indentation | not significant |
| Identifier | ASCII letters, digits and `_`; case-sensitive |
| Opening `{` | MUST end the line that starts the block |
| Closing `}` | MUST stand on its own line, except `} else {` and `} else if … {` |
| Number | any fasm2 form: `10`, `-4`, `0xFF`, `0FFh`, `101b`, `1_000` |
| Character | `'A'`, passed to fasm2 as a number |
| String | `"text"` or `'text'` |

### Escape sequences

Processed in `str` values and in `&"…"` values of struct literals, but not in `panic`:

| Escape | Bytes |
|---|---|
| `\n` | 10 |
| `\t` | 9 |
| `\r` | 13 |
| `\0` | 0 |
| `\\` | `\` |

A string MUST NOT contain a single quote [D1].

### Reserved words

These names MUST NOT be used for variables, functions, fields or labels:

- **Registers:** `ret0 ret1 r0 r1 l0 l1 l2 l3`
- **Types:** `str i8 u8 i16 u16 i32 u32 i64 u64`
- **Keywords:** `use define fn let struct impl return if else loop for in match break continue panic os self Self`
- **fasm2:** register names, instructions, directives, size names. For example, a function called `add` does not assemble

Names starting with `__` are reserved for the transpiler (section 15).

## 3. Registers

| Plang | x86-64 | Role |
|---|---|---|
| `ret0` | `rax` | first return value, system call number |
| `ret1` | `rdx` | second return value, 3rd argument |
| `r0` | `rdi` | 1st argument |
| `r1` | `rsi` | 2nd argument |
| `l3` | `r10` | 4th argument, 3rd local |
| `l1` | `r8` | 5th argument, 1st local |
| `l2` | `r9` | 6th argument, 2nd local |
| `l0` | `r11` | 4th local, temporary in conditions |

Plang names are replaced wherever they occur as whole words, including inside inline assembly. Text in quotes is never changed. Native register names MAY also be used in inline assembly.

### Allocation

| Purpose | Registers, in order |
|---|---|
| Passing arguments to functions and system calls | `rdi rsi rdx r10 r8 r9` |
| Holding named arguments inside a function | `rbx rbp r12 r13 r14 r15` |
| Named locals | `r8 r9 r10 r11` |

### What survives a call

| Register | Function call | System call |
|---|---|---|
| `rbx rbp r12–r15` (named arguments) | kept | kept |
| `r8 r9 r10` (locals 1–3) | **not kept** if the callee uses them, or if they carry arguments | kept, unless they carry arguments |
| `r11` (local 4) | **not kept** | **not kept** |
| `rax rcx rdx rdi rsi` | not kept | `rdi rsi rdx` keep the passed arguments; `rax` and `rcx` change |

A program that needs a local after a call MUST save it itself, for example with `push` and `pop`.

## 4. Types

| Type | Bytes | Data directive |
|---|---|---|
| `i8` `u8` | 1 | `db` |
| `i16` `u16` | 2 | `dw` |
| `i32` `u32` | 4 | `dd` |
| `i64` `u64` | 8 | `dq` |
| `str` | text | `db` |
| `&str` | 8 | `dq` (struct fields); address in a register (arguments) |
| `&Name` | 8 | address of a struct; argument types only |
| `[T; N]` | N × size of T | directive of T; T is an integer type, N ≥ 1 |

Types determine the size of **data in memory**. Every value in a register is 64 bits wide, whatever its declared type: `let c: u8 = 1` as a local occupies all of `r8`. Signedness has no effect; comparisons and division are always signed.

## 5. Top level

### 5.1 `use`

| Form | Result |
|---|---|
| `use "file.p"` | the file is transpiled and merged at this point |
| `use 'file.inc'` | `include '…'` with the absolute path |

- Quotes MAY be single or double.
- The file is searched for in the directory of the current file, then in each parent directory. Structs used by `impl` methods are only pre-scanned when the path is relative to the current file, so that form is preferred.
- A `.p` file is merged at most once, however many files use it.
- A missing `.p` file causes a warning and is skipped. Any other missing file is emitted as written.
- All names share one namespace. A file knows the constants, structs, methods and instances of the files merged before it, and those that stand before its `use` line. Its own `impl` blocks are known from its first line.

### 5.2 `define`

```rust
define SIZE 16
```
```asm
define SIZE 16
```

A symbolic constant, usable in expressions and conditions and as the length of an array **in a struct field**. For the last use, the value MUST be a decimal number with no comment on the line. It cannot be used as the length of an array in `let` [D2].

### 5.3 Global `let`

```rust
let msg: str = "Hi\n"
let count: i64 = 5
let small: u16 = 2
let total = 7
let ptr: i64 = msg
```
```asm
msg db 'Hi', 10
__msg_len = $ - msg
db 0
count dq 5
small dw 2
total dq 7
ptr dq msg
```

- Without a type, the value is `u64`.
- The value is a constant that fasm2 can compute. A label name gives its address.
- After every `db` line the transpiler adds `__name_len`, the length in bytes, and a zero byte. This applies to `str`, `i8` and `u8` values and initialized byte arrays.
- `__name_len` MAY be used directly, for example `os.write(1, msg, __msg_len)`. It is the only reliable way to get the length of a global string at compile time.
- A value MUST be given, except for arrays and structs.
- `let name: Name = Name.new(args)` creates a struct that is initialized when the program starts (section 13.3).

### 5.4 Global arrays

```rust
let buf: [u8; 64]
let table: [i64; 4] = [0; 4]
let ones: [i32; 4] = [1; 4]
```
```asm
buf rb 64
table dq 4 dup(0)
ones dd 4 dup(1)
```

The length comes from the type. The only initializer is `[value; count]`.

### 5.5 Data lines without `let`

```rust
greeting str 'Hello'
limit u32 100
flags = 5
```
```asm
greeting db 'Hello'
__greeting_len = $ - greeting
db 0
limit dd 100
flags = 5
```

The form is `name type value`. Any other line outside a function is placed in the data segment unchanged, so fasm2 data directives and constants MAY be written directly.

### 5.6 Removed lines

Lines starting with `format`, `segment`, `section`, `entry` or `global` are dropped everywhere, because the transpiler emits these directives itself.

## 6. Functions

### 6.1 Definition

```rust
fn sum(x: i64, y: i64) {
    ret0 = x
    ret0 += y
}
```
```asm
sum:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rax, rbx
    add rax, rbp
.sum_epilogue:
    pop rbp
    pop rbx
    ret
```

- At most 6 arguments. Further ones are ignored.
- Argument types are optional. Only `&Name` changes the output (section 12.4).
- A return type (`fn sum(x: i64) -> i64 {`) is accepted and ignored.
- One callee-saved register is pushed per argument.
- Named arguments MUST NOT be the target of `=` [D3]. Compound assignment and `++`/`--` are allowed.

### 6.2 Without arguments

```rust
fn one() {
    ret0 = 1
}
```
```asm
one:
    mov rax, 1
    ret
```

The final `ret` is added if it is missing.

### 6.3 `main`

```rust
fn main() {
    os.exit(0)
}
```
```asm
entry _start
_start:
    mov rax, 60
    mov rdi, 0
    syscall
```

If the program has static instances (section 13.3), the calls of their constructors stand between `_start:` and the first statement.

`main` is the entry point. It takes no arguments, gets no epilogue, and MUST end with `os.exit`. It MUST NOT use `return`, because there is no caller to return to.

### 6.4 `return`

```rust
return a, b
```
```asm
        mov rax, rbx
        mov rdx, rbp
    jmp .f_epilogue
```

| Form | Result |
|---|---|
| `return` | leaves the function; `ret0` and `ret1` keep their values |
| `return x` | `x` in `ret0` |
| `return x, y` | `x` in `ret0`, `y` in `ret1`, assigned in that order |

In a function without arguments, `ret` is emitted instead of the jump. Returned values MUST be single operands [D4]. The second value MUST NOT be `ret0` [D21].

## 7. Local `let`

### 7.1 Values

```rust
let c: i64 = a
let d = c + 1
```
```asm
    mov r8, rbx
    mov r9, r8
    add r9, 1
```

- The value is a single operand, a memory operand `[address]` or an expression (section 9).
- A register is taken from `r8 r9 r10 r11` and stays occupied until the end of the function. Blocks do not form scopes.
- At most **4** locals per function. This includes `for` counters, strings, arrays and method results. The fifth `let` produces no code [D5].
- A name MUST be declared only once per function; a second declaration does not replace the first.

### 7.2 Strings and arrays

```rust
let s: str = "ab"
let buf: [u8; 8]
```
```asm
s db 'ab'
__s_len = $ - s
db 0
buf rb 8
```
```asm
    mov r8, s
    mov r9, buf
```

The data is placed in the data segment and exists once, not once per call. The local holds its address. Names of local strings and arrays MUST be unique in the whole program.

### 7.3 Length of a string

For a function argument, bytes are counted up to the zero byte at run time:

```rust
fn length(s: &str) {
    let n = s.len()
    ret0 = n
}
```
```asm
length:
    push rbx
    mov rbx, rdi
    xor r8, r8
.strlen_start_3:
    cmp byte [rbx + r8], 0
    je .strlen_done_3
    inc r8
    jmp .strlen_start_3
.strlen_done_3:
    mov rax, r8
.length_epilogue:
    pop rbx
    ret
```

`.len()` is recognized only as the whole value of a `let` or of a field in a struct literal. For data labels in `let`, see [D6]; use `__name_len` instead.

## 8. Assignment

### 8.1 Targets

| Target | Example |
|---|---|
| Plang register | `ret0 = 1` |
| Local variable | `c = 1` |
| Memory | `[a] = 1`, `[a + 8] = b`, `byte [a] = 1` |
| Struct field | `x = 1`, `p.x = 1`, `self.x = 1` |

A named argument or a native register such as `rcx` MUST NOT be a target; use `mov a, 1` or `mov rcx, 1` [D3].

### 8.2 Registers

```rust
ret0 = b
ret1 = [a + 8]
r0 = &msg
```
```asm
    mov rax, rbp
    mov rdx, [rbx + 8]
    mov rdi, msg
```

`&name` is the address of a data label. A label name without `&` means the same. Assigning a register to itself produces no code.

### 8.3 Memory

```rust
[a] = b
[a] = 5
byte [a] = 1
[a + 8] = [b]
byte [a] = byte [b]
```
```asm
    mov [rbx], rbp
    mov qword [rbx], 5
    mov byte [rbx], 1
    mov rax, [rbp]
    mov [rbx + 8], rax
    movzx rax, byte [rbp]
    mov byte [rbx], al
```

- Sizes: `byte`, `word`, `dword`, `qword`. Without a size, a decimal number is stored as `qword`. For any other constant (`0xFF`, `'A'`, a `define` name) the size MUST be written.
- Memory-to-memory copies go through `rax` and destroy `ret0`. They MUST be 8 bytes, or 1 byte with `byte` on both sides.
- Reading a single byte into a register is done with inline assembly: `movzx rax, byte [a]`.

### 8.4 Compound assignment

```rust
ret0 += a
ret0 -= 1
ret0 *= b
ret0 &= 255
ret0 |= 1
ret0 ^= 2
[a] += 1
```
```asm
    add rax, rbx
    sub rax, 1
    imul rax, rbp
    and rax, 255
    or rax, 1
    xor rax, 2
    add qword [rbx], 1
```

The right side MUST be a single operand. `*=` requires a register target. There is no `/=`, `%=`, `<<=` or `>>=`.

### 8.5 Increment and decrement

```rust
b++
ret0--
```
```asm
    inc rbp
    dec rax
```

These are statements, not expressions. For memory and struct fields use `+= 1` and `-= 1` [D7].

## 9. Expressions

An expression has **one** operator and two operands. It is allowed in a local `let` and in an assignment to a plang register or a local.

```rust
ret0 = a + b
ret0 = a - b
ret0 = a * b
ret0 = a & b
ret0 = a | b
ret0 = a ^ b
ret0 = a << 2
ret0 = a >> 2
```
```asm
    mov rax, rbx
    add rax, rbp
    mov rax, rbx
    sub rax, rbp
    mov rax, rbx
    imul rax, rbp
    mov rax, rbx
    and rax, rbp
    mov rax, rbx
    or rax, rbp
    mov rax, rbx
    xor rax, rbp
    mov rax, rbx
    shl rax, 2
    mov rax, rbx
    shr rax, 2
```

- `>>` is a logical shift. The shift count MUST be a constant or `cl`.
- If the target is the left operand, the `mov` is omitted: `ret0 = ret0 + 1` gives `add rax, 1`.
- The target MUST NOT be the right operand [D8].
- Two operators are possible only when fasm2 can compute the rest as a constant: `ret0 = 2 + 3 * 4`.
- Operators inside `[]` belong to the address: `ret0 = [a + 8]` is a memory read, not an addition.

### Division and remainder

```rust
let q = a / b
let r = a % b
```
```asm
    mov rax, rbx
    xor rdx, rdx
    mov rcx, rbp
    idiv rcx
    mov r8, rax
    mov rax, rbx
    xor rdx, rdx
    mov rcx, rbp
    idiv rcx
    mov r9, rdx
```

Both destroy `rax`, `rcx` and `rdx`. The left operand MUST NOT be negative [D9]. The right operand MUST NOT be `ret0` or `ret1`, because these registers are overwritten before it is read.

## 10. Control flow

Labels are local to the function and numbered through the file.

### 10.1 Conditions

| Form | Output |
|---|---|
| `x == y`, `!=`, `<`, `>`, `<=`, `>=` | `cmp x, y` and a conditional jump |
| `x + n < y`, `x - n < y` | the left side is computed in `r11`, then compared |
| `x` | `test x, x`; true if not zero |
| `c1 \|\| c2` | true if either holds; the second is skipped if the first is true |
| `c1 && c2` | true if both hold; only in `if`, not in `else if` [D10] |

- Comparisons are signed.
- One `||` or one `&&` per condition [D10].
- The left operand MUST be a register: a plang register, local or named argument. The right operand is a register, a constant or a memory operand.
- Arithmetic is allowed on the left side only, with one `+` or `-`. It destroys `r11`, the fourth local.
- Parentheses and `!` are not supported.

### 10.2 `if`

```rust
if a > 1 {
    ret0 = 1
}
```
```asm
    cmp rbx, 1
    jle .__else_1
        mov rax, 1
.__else_1:
.__if_end_2:
```

The condition is inverted and jumps over the block.

```rust
if a == 1 {
    ret0 = 1
} else if a == 6 || b == 9 {
    ret0 = 2
} else {
    ret0 = 3
}
```
```asm
    cmp rbx, 1
    jne .__else_1
        mov rax, 1
    jmp .__if_end_2
.__else_1:
    cmp rbx, 6
    je .__or_body_4
    cmp rbp, 9
    jne .__else_3
.__or_body_4:
        mov rax, 2
    jmp .__if_end_2
.__else_3:
        mov rax, 3
.__if_end_2:
```

```rust
if a > 1 && b < 5 {
    ret0 = 1
}
```
```asm
    cmp rbx, 1
    jle .__else_1
    cmp rbp, 5
    jge .__else_1
        mov rax, 1
.__else_1:
.__if_end_2:
```

```rust
if a - b >= 3 {
    ret0 = 1
}
```
```asm
    mov r11, rbx
    sub r11, rbp
    cmp r11, 3
    jl .__else_1
        mov rax, 1
.__else_1:
.__if_end_2:
```

```rust
if a {
    ret0 = 1
}
```
```asm
    test rbx, rbx
    jz .__else_1
        mov rax, 1
.__else_1:
.__if_end_2:
```

### 10.3 `loop`

```rust
loop {
    ret0++
    if ret0 == 9 {
        break
    }
}
```
```asm
.__loop_1:
        inc rax
        cmp rax, 9
        jne .__else_3
            jmp .__loop_end_2
.__else_3:
.__if_end_4:
    jmp .__loop_1
.__loop_end_2:
```

### 10.4 `for`

```rust
for i in 0..a {
    ret0 += i
}
```
```asm
    mov r8, 0
.__for_1:
    cmp r8, rbx
    jge .__for_end_2
        add rax, r8
    inc r8
    jmp .__for_1
.__for_end_2:
```

- `x..y` excludes `y`; `x..=y` includes it (`jg` instead of `jge`). The step is always 1.
- Bounds are single operands. The end is compared again on every iteration.
- The counter takes a local register for the rest of the function. If none is free, `rcx` is used and the counter has no name.

### 10.5 `break` and `continue`

Both act on the nearest `loop` or `for`; there are no loop labels.

| Statement | In `loop` | In `for` |
|---|---|---|
| `break` | `jmp` to the end label | `jmp` to the end label |
| `continue` | `jmp` to the start label | `inc` of the counter, then `jmp` to the start label |

### 10.6 `match`

```rust
match a {
    1 => {
        ret0 = 10
    }
    2 => g()
    _ => {
        ret0 = 30
    }
}
```
```asm
        cmp rbx, 1
        jne .__match_arm_1_2
            mov rax, 10
        jmp .__match_end_1
.__match_arm_1_2:
        cmp rbx, 2
        jne .__match_arm_1_3
            call g
        jmp .__match_end_1
.__match_arm_1_3:
            mov rax, 30
        jmp .__match_end_1
.__match_arm_1_4:
.__match_end_1:
```

- Arms are tested in order. `_` matches everything and MUST be last. Without it, an unmatched value does nothing.
- A pattern is one constant, `define` name or register. Ranges and alternatives are not supported.
- **Block arm:** `pattern => {`, statements, then `}` on its own line without a comma. The block MUST NOT contain `if`, `loop`, `for` or `match` [D11].
- **Single-line arm:** only a call without arguments, `g()`, or one inline assembly instruction, `mov rax, 1`. A trailing comma is allowed. Everything else needs a block arm [D11].

## 11. Calls

### 11.1 Functions

```rust
g(b, a)
```
```asm
    mov rdi, rbp
    mov rsi, rbx
    call g
```

- A call is a complete statement. Its results are in `ret0` and `ret1` afterwards. It cannot be used as a value [D12].
- An argument is one operand: a constant, name, `&label` or memory operand. Constant expressions such as `1 + 2` are allowed.
- An argument MUST NOT be a string literal; declare the string with `let` and pass its name.
- Argument moves are reordered so that a register is read before it is overwritten. Two arguments that need each other's registers, as in `g(r1, r0)`, cannot be reordered [D21].

### 11.2 System calls

```rust
os.write(1, msg, 3)
```
```asm
    mov rax, 1
    mov rdi, 1
    mov rsi, msg
    mov rdx, 3
    syscall
```

At most 6 arguments. The result is in `ret0`; values from −4095 to −1 are errors. `rcx` and `r11` are destroyed. `ret0` MUST NOT be an argument [D13].

| Group | Calls and numbers |
|---|---|
| Files | `read` 0, `write` 1, `open` 2, `close` 3, `stat` 4, `fstat` 5, `lstat` 6, `poll` 7, `lseek` 8, `ioctl` 16, `access` 21, `pipe` 22, `dup` 32, `dup2` 33, `fcntl` 72, `openat` 257 |
| Memory | `mmap` 9, `mprotect` 10, `munmap` 11, `brk` 12 |
| Directories, permissions | `getcwd` 79, `chdir` 80, `mkdir` 83, `rmdir` 84, `unlink` 87, `chmod` 90, `chown` 92 |
| Processes | `getpid` 39, `clone` 56, `fork` 57, `execve` 59, `exit` 60, `wait4` 61, `kill` 62, `getuid` 102, `getgid` 104, `gettid` 186 |
| Network | `socket` 41, `connect` 42, `accept` 43, `bind` 49, `listen` 50 |

Any other call is made by loading the registers and writing `syscall`:

```rust
ret0 = 35
r0 = a
r1 = 0
syscall
```
```asm
    mov rax, 35
    mov rdi, rbx
    mov rsi, 0
    syscall
```

### 11.3 `panic`

```rust
panic("boom")
```
```asm
__panic_str_0 db 'boom', 10
```
```asm
    mov rax, 1
    mov rdi, 2
    mov rsi, __panic_str_0
    mov rdx, 5
    syscall
    mov rax, 60
    mov rdi, 1
    syscall
```

Writes the text and a newline to stderr and exits with code 1. The argument MUST be a string literal. Escape sequences are not processed. With any other argument, the line is an ordinary call of a user function named `panic`.

## 12. Structs

### 12.1 Definition

```rust
struct Point {
    x: i64
    y: i64,
    tag: u8
    data: [u8; 16]
}
```
```asm
struc Point
    label .
    .x dq ?
    .y dq ?
    .tag db ?
    .data db 16 dup ?
end struc
```

- One field per line; the comma is optional.
- Fields are laid out in order **without alignment padding**. Offsets here are 0, 8, 16 and 17.
- Field types: integers, `&str` and arrays. A field of any other type, such as another struct, stops the assembler with a message. So does an array whose length is neither a number nor a known `define`. The element type and the length are separated by a semicolon: `[i64; 4]`.

### 12.2 Instances

```rust
let p: Point
```
```asm
p Point
```

For an instance that is initialized by a constructor, see section 13.3.

An instance always lives in the data segment and exists once, even when declared inside a function. It takes no local register. Its name MUST be unique in the whole program.

### 12.3 Struct literals

```rust
let p: Point {
    x: a
    y: 2
}
```
```asm
p Point
```
```asm
    mov qword [p.x], rbx
    mov qword [p.y], 2
```

This is the form inside a function. Fields that are not listed keep their previous contents. Each value is written as 8 bytes, so only 8-byte fields are allowed here [D14].

| Field value | Meaning |
|---|---|
| `5`, `name` | constant, local, argument or label address |
| `&label` | address of a label |
| `&"text"` | address of a new string `__anon_str_N` |
| `label.len()` | `__label_len` |

Outside functions, a literal produces field data instead of an instance. It is usable only for direct access such as `[p.x]` [D15].

### 12.4 Access

**By name**, for an instance in the same program:

```rust
ret0 = [p.x]
[p.x] = 1
byte [p.tag] = 1
[p.x] += 1
```
```asm
    mov rax, [p.x]
    mov qword [p.x], 1
    mov byte [p.tag], 1
    add qword [p.x], 1
```

For fields that are not 8 bytes wide, the size MUST be written when storing a constant.

**Through a pointer argument** of type `&Name`:

```rust
fn move_to(p: &Point, v: i64) {
    p.x = v
    ret0 = p.y
    p.y += 1
    p.data[v] = 7
    ret1 = y
}
```
```asm
move_to:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov [rbx], rbp
    mov rax, [rbx + 8]
    add qword [rbx + 8], 1
    mov byte [rbx + 17 + rbp], 7
    mov rdx, [rbx + 8]
.move_to_epilogue:
    pop rbp
    pop rbx
    ret
```

- The bare name `field` MAY be used instead of `p.field`. If several `&Name` arguments have the field, it belongs to the first of them. A local or argument with the same name hides the bare name, but not `p.field`, `self.field` or `[instance.field]`.
- `field[index]` becomes `byte [reg + offset + index]` for byte arrays and `[reg + offset + index*size]` for wider ones. The index is one register or constant.
- Only 8-byte fields and elements can be read and written reliably. Elements of byte arrays can be written, and copied to other bytes, but not read into a register. Other sizes: [D14].
- An 8-byte field MAY be used in a condition or as the value of `match`: `if p.x > 1` becomes `cmp qword [rbx], 1`. A comparison of two memory operands goes through `r11` and destroys the fourth local. Narrower fields: [D14].
- A function MAY have several `&Name` arguments, also of the same struct.

**Through a local pointer.** A local with a struct as its type and a value holds the address of an instance:

```rust
fn next(p: &Point, q: &Point) {
    let c: Point = q
    ret0 = c.y
    p.x = c.y
}
```
```asm
    mov r8, rbp
    mov rax, [r8 + 8]
    mov rax, [r8 + 8]
    mov [rbx], rax
```

- The value is an operand, `&instance`, or a method call that returns a pointer: `let c: Point = object.method(args)`. Methods can be called on `c`.
- The fields need the name of the pointer: `c.field`, not `field`.
- The pointer takes one of the 4 registers for locals and is not kept across calls.
- Without a value, `let c: Point` creates an instance (section 12.2). `let c: Point = Point.new()` creates an instance as well (section 13.3).
- Outside functions, a pointer is declared as `let c: i64 = instance` and gives no access to fields. A struct as its type stops the assembler with a message.

An instance is passed as `move_to(p, 1)` or `move_to(&p, 1)`; the output is the same.

## 13. Methods

### 13.1 `impl`

```rust
struct Counter {
    value: i64
}
impl Counter {
    fn add(n: i64) {
        self.value += n
        return self.value
    }
}
let c: Counter
fn main() {
    c.add(3)
    let v = c.add(4)
    os.exit(v)
}
```
```asm
entry _start
_start:
    mov rdi, c
    mov rsi, 3
    call Counter_add
    mov rdi, c
    mov rsi, 4
    call Counter_add
    mov r8, rax
    mov rax, 60
    mov rdi, r8
    syscall
Counter_add:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    add [rbx], rbp
        mov rax, [rbx]
    jmp .Counter_add_epilogue
.Counter_add_epilogue:
    pop rbp
    pop rbx
    ret
```

- A method `m` of `Name` becomes the function `Name_m`. The object is its first argument, so a method has at most 5 of its own.
- `self` is implicit and MUST NOT appear in the argument list [D18].
- `self.field` follows the rules of section 12.4.
- Inside an `impl` block, `Self` is the name of the struct: `other: &Self`, `let t: Self = …`, `Self.new(args)`.
- A struct MAY have several `impl` blocks. An `impl` block MUST contain only methods.
- Two method names are reserved: `new` for the constructor (section 13.3) and `destroy` for the destructor (section 13.4).

### 13.2 Method calls

| Form | Allowed |
|---|---|
| `object.method(args)` as a statement | yes |
| `let v = object.method(args)`, `let v: T = object.method(args)` | yes, inside functions |
| `method(args)` inside the same `impl`, as a statement | yes, calls the method on the same object |
| `self.method(args)` in a method, `argument.method(args)` for an argument of type `&Name`, in both forms above | yes |
| `x = object.method(args)`, or use in an expression | no [D12] |

`object` MUST be an instance declared earlier, in the same file or in a file merged earlier with `use`. The `impl` block MAY be in a third file, under the same condition. An argument of type `&Name` hides an instance with the same name.

```rust
fn twice(c: &Counter, n: i64) {
    c.add(n)
    c.add(n)
}
```
```asm
    mov rdi, rbx
    mov rsi, rbp
    call Counter_add
    mov rdi, rbx
    mov rsi, rbp
    call Counter_add
```

### 13.3 Instances with a constructor: `Name.new(args)`

```rust
struct Size {
    w: i64
    h: i64
    area: i64
}
impl Size {
    fn new(w: i64, h: i64) {
        Self {
            w: w
            h: h
            area: w * h
        }
    }
}
let s: Size = Size.new(10, 20)
fn main() {
    os.exit(0)
}
```
```asm
s Size
```
```asm
entry _start
_start:
    mov rdi, s
    mov rsi, 10
    mov rdx, 20
    call Size_new
    mov rax, 60
    mov rdi, 0
    syscall
Size_new:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov qword [rbx], rbp
    mov qword [rbx + 8], r12
    mov rcx, rbp
    imul rcx, r12
    mov qword [rbx + 16], rcx
.Size_new_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
```

**Declaration.** `let name: Name = Name.new(args)`. The type MAY be omitted; if given, it MUST be the struct whose `new` is called.

- The instance is uninitialized memory at the end of the data segment. It takes no space in the executable and is filled with zeros by the system.
- The result is an ordinary instance (section 12.2): access by name, methods and passing by address are all available.
- `new` takes at most 5 arguments. An argument is a constant, `label` or `&label`, `&"text"`, `label.len()`, or memory such as `[count]`, which is read at the time of the call. Inside a function, arguments, locals, registers and fields are allowed as well.

**Outside functions** the instance is *static*:

- `_start` calls the constructor before the first statement of `main`. Instances are initialized in the order of their declarations. A file merged with `use` counts at the position of the `use` line.
- A constructor MAY use instances declared earlier. Instances declared later still contain zeros.

**Inside a function** the constructor is called where the declaration stands:

```rust
let p: Size = Size.new(a, 5)
```
```asm
p Size
```
```asm
    mov rdi, p
    mov rsi, rbx
    mov rdx, 5
    call Size_new
```

- The constructor runs every time the declaration is reached, for example in each pass of a loop.
- The memory is static, as for every instance. There is one `p`, shared by all calls of the function, also recursive ones. A pointer to it stays valid after the function returns, but the next run of the declaration overwrites the contents. Fields that the constructor does not set keep their previous values.
- The declaration is a call: locals are not kept across it (section 3).

**Constructor.** `new` is compiled to the function `Name_new`, whose first argument is the address of the instance. All rules for methods apply (section 13.1): `self` is implicit, and any statements MAY stand before and after the literal, including calls of other methods. The function is emitted only if the program calls it.

**Literal.** `Self { … }` or `Name { … }`, on one or several lines. The comma between fields is optional. Fields that are not listed are left unchanged.

| Field value | Meaning |
|---|---|
| `5`, `'c'`, `name` | constant, `define`, argument, local, register or label address. The name of a type, as in `size: u64`, is not a value |
| `self.other`, `[label]` | value read from memory |
| `a + b` | expression with one operator (section 9) |
| `&label` | address of a label |
| `&"text"` | address of a new string `__anon_str_N` |
| `label.len()` | `__label_len`; for an argument, assign `argument.len()` to a local first |
| `[value; count]` | fills an array field. The number of elements comes from the type of the field |

- Values are stored with the size of the field, so fields of all integer types are allowed.
- `rcx` is used for intermediate values. `ret0` and `ret1` MAY be used as values, but `/` and `%` overwrite them.
- Array fields are filled last, with `rep stos`. This overwrites `rax`, `rcx` and `rdi`.

**Mistakes** that the transpiler recognizes stop the assembler with a message: a struct without `new`, a different declared type, too many arguments, an unknown field, or a wrong value for an array field. The number of arguments is otherwise not checked.

### 13.4 Destructor `destroy`

```rust
struct Handle {
    fd: i64
    flags: i64
}
impl Handle {
    fn destroy(code: i64) {
        self.fd += code
        return self.fd
    }
}
let h: Handle
fn main() {
    h.destroy(3)
    os.exit(0)
}
```
```asm
    mov rdi, h
    mov rsi, 3
    call Handle_destroy
```
```asm
Handle_destroy:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    add [rbx], rbp
        mov rax, [rbx]
    jmp .Handle_destroy_epilogue
.Handle_destroy_epilogue:
    push rax
    mov rdi, rbx
    mov rcx, 16
    xor rax, rax
    rep stosb
    pop rax
    pop rbp
    pop rbx
    ret
```

`destroy` contains the final logic of a struct. It is an ordinary method: the body is arbitrary, it takes up to 5 arguments, MAY return values, and is called in any of the forms of section 13.2. Two things are added.

**The memory is cleared.** When `destroy` returns, on every path, all bytes of the instance are filled with zeros. `ret0` and `ret1` are kept. The memory itself is static and stays reserved. A destructor that ends the program with `os.exit` or `panic` does not clear anything.

**The name is removed.** After `object.destroy(args)`, the name MUST NOT be used again in the same block or in blocks inside it. Any use, including a second `destroy`, stops the assembler with a message. The check follows the text of one function, so these cases are the responsibility of the program:

- use after the end of the block, for example after an `if` whose branch destroyed the object;
- the next pass of a loop, if the object was declared outside the loop;
- use in other functions, or through another pointer to the object.

In these cases the program sees an instance filled with zeros, and a second `destroy` runs the body again.

`destroy` is never called automatically, neither at the end of a block nor at the end of the program. An instance declared with `Name.new(args)` inside a loop or function is created again when its declaration is reached, also after `destroy`.

Calling `destroy` for a struct without this method stops the assembler with a message.

## 14. Inline assembly

Any line inside a function that matches none of the forms above is emitted as it is. This makes the whole of fasm2 available without special syntax:

```rust
push r8
movzx rax, byte [a]
lea rcx, [b + 16]
cmp rax, rcx
jb .below
xor eax, eax
.below:
pop r8
```
```asm
    push r8
    movzx rax, byte [rbx]
    lea rcx, [rbp + 16]
    cmp rax, rcx
    jb .below
    xor eax, eax
.below:
    pop r8
```

- Argument names, local names, plang registers and fields of `&Name` arguments are replaced in these lines too.
- `push` and `pop` MUST be balanced before the function ends.
- Labels inside a function MUST start with a dot. A label without one starts a new scope, and the generated local labels, such as `.f_epilogue`, are no longer found.
- fasm2 block directives (`if … end if`, `match`, `repeat`) are not supported inside `.p` functions, as some of them collide with plang keywords. Put such code in an `.inc` file and `use` it.

## 15. Generated names

| Name | Origin |
|---|---|
| `_start` | `main` |
| `Name_method` | method of an `impl` block |
| `Name_new` | constructor `new` of an `impl` block |
| `Name_destroy` | destructor `destroy` of an `impl` block |
| `__name_len` | length of the byte data `name` |
| `__anon_str_N` | `&"text"` in a struct literal or an argument of `new` |
| `__panic_str_N` | text of `panic` |
| `.name_epilogue` | exit point of the function `name` |
| `.__loop_N`, `.__loop_end_N` | `loop` |
| `.__for_N`, `.__for_end_N` | `for` |
| `.__else_N`, `.__if_end_N`, `.__or_body_N` | `if` |
| `.__match_arm_M_N`, `.__match_end_M` | `match` |
| `.strlen_start_N`, `.strlen_done_N` | `.len()` of an argument |

## 16. Known deviations

Each entry was reproduced with the current transpiler. D14 and D15 are in both tables because they show up in both ways. When one is fixed, the entry is removed and the affected section is updated.

### Wrong result without an error

These are the most dangerous: the program can assemble and run.

| ID | Source | What happens | Use instead |
|---|---|---|---|
| D3 | `arg = value`, `rcx = value` | emitted as it is; fasm2 then treats `rbx` or `rcx` as a new name for the value in the **whole program**. Some cases fail to assemble, others do not | `mov arg, value` |
| D6 | `let n = s.len()` for a data label | the length also counts everything placed after the string, at least the zero byte | `__s_len` |
| D8 | `c = a - c` | the right operand is overwritten first; gives 0 | `ret0 = a - c`, then `c = ret0` |
| D9 | `a / b`, `a % b` with negative `a` | `rdx` is cleared instead of sign-extended | inline `cqo` and `idiv` |
| D13 | `os.exit(ret0)` | `rax` is overwritten by the call number first | `r0 = ret0`, `ret0 = 60`, `syscall` |
| D14 | access to fields and elements narrower than 8 bytes, `field = 1`, `ret0 = field` | 8 bytes are written, destroying the following data, or read, including it | `byte [p.field] = 1` on a named instance; `movzx` with an explicit address |
| D15 | `u8` fields in a global literal | a zero byte is inserted after the field, so later offsets are wrong | set fields inside a function |
| D18 | `fn m(self, n: i64)` in `impl` | `self` is counted twice and all arguments shift by one | `fn m(n: i64)` |
| D21 | `g(r1, r0)`, `return ret1, ret0` | the first move overwrites the source of the second | copy one value to a local first |

### Rejected by the assembler

| ID | Source | What happens | Use instead |
|---|---|---|---|
| D1 | `"it's"` | the quote ends the fasm2 string | `39` in a raw `db` line |
| D2 | `let b: [u8; SIZE]` | without a value the declaration disappears; with one, invalid code | a literal length |
| D4 | `return a + b`, `ret0 += b + 1` | the expression is passed on as one operand | compute into `ret0` first |
| D5 | fifth local in a function | only a `; TODO` comment is emitted (nothing for a method result), and the name is undefined | at most 4 locals |
| D7 | `field++`, `[a]++` | no operand size | `field += 1` |
| D10 | a second `\|\|` or `&&`; `&&` in `else if` | passed on inside `cmp` | nested `if` |
| D11 | nested blocks in a `match` arm; `x => ret0 = 1`, `x => c++`, `x => g(1)`, `x => return` | the first `}` closes the arm; the statement is not translated | `if` / `else if`; a block arm |
| D12 | `ret0 = f(x)`, `let v = f(x)` | passed on as an operand of `mov` | `f(x)`, then `ret0` |
| D14 | reading an element of a byte array, `ret0 = data[i]`, or a narrow field by name, `ret0 = [p.tag]` | operand sizes do not match | `movzx` with an explicit address |
| D15 | method call on, or address of, a global literal | the object label is undefined | `let p: Name = Name.new()` |
| D23 | `x += 1 // text`, `x++ // text`, `panic("…") // text` | the comment is taken as part of the statement, or the statement is not recognized | the comment on its own line |

### Forms that do not exist

`while`, `else` on its own line, `else if` without a preceding `}`, `!x`, `/=`, `%=`, `<<=`, `>>=`, `pub`, `const`, `mut`, `true`/`false`, nested structs, one-line struct literals in `let`, one-line blocks, indexing of anything but struct fields, block scopes, stack variables, floating-point types.

The README currently shows three of these forms as working: explicit `self` [D18], the one-line literal `let c: Counter { value: 0, step: 1 }`, and the registers `r2` and `r3`.

## 17. Grammar

Informal summary. `{ x }` means zero or more, `[ x ]` optional, `NL` the end of a line.

```
program     = { use | define | global_let | data_line | struct | impl | function }

use         = "use" STRING NL
define      = "define" NAME TEXT NL
global_let  = "let" NAME ":" type "=" constant NL
            | "let" NAME "=" constant NL
            | "let" NAME ":" array [ "=" "[" constant ";" NUMBER "]" ] NL
            | instance
data_line   = NAME type constant NL | FASM_LINE NL

struct      = "struct" NAME "{" NL { NAME ":" type [","] NL } "}" NL
impl        = "impl" NAME "{" NL { constructor | function } "}" NL
constructor = "fn" "new" "(" [ param { "," param } ] ")" "{" NL { statement | literal } "}" NL
literal     = ( "Self" | NAME ) "{" [ NL ] { NAME ":" value [","] [ NL ] } "}" NL
value       = expr | "&" STRING | NAME ".len()" | "[" operand ";" ( NUMBER | NAME ) "]"

function    = "fn" NAME "(" [ param { "," param } ] ")" [ "->" type ] "{" NL
              { statement } "}" NL
param       = NAME [ ":" type ]

statement   = local_let | assign | incdec | call | syscall | panic | return
            | if | loop | for | match | "break" NL | "continue" NL | FASM_LINE NL
local_let   = "let" NAME ":" ( NAME | "Self" ) "=" ( operand | method_call ) NL
            | "let" NAME [ ":" type ] "=" ( expr | method_call | NAME ".len()" ) NL
            | "let" NAME ":" "str" "=" STRING NL
            | "let" NAME ":" array [ "=" "[" constant ";" NUMBER "]" ] NL
            | instance
instance    = "let" NAME ":" NAME NL
            | "let" NAME ":" NAME "{" NL { NAME ":" value [","] NL } "}" NL
            | "let" NAME [ ":" NAME ] "=" ( NAME | "Self" ) ".new(" [ new_arg { "," new_arg } ] ")" NL
new_arg     = operand | "&" STRING | NAME ".len()"
assign      = target "=" expr NL
            | operand ( "+=" | "-=" | "*=" | "&=" | "|=" | "^=" ) operand NL
incdec      = NAME ( "++" | "--" ) NL
expr        = operand [ ( "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "<<" | ">>" ) operand ]
call        = ( NAME | method ) "(" [ operand { "," operand } ] ")" NL
method_call = method "(" [ operand { "," operand } ] ")"
method      = NAME "." NAME
syscall     = "os." NAME "(" [ operand { "," operand } ] ")" NL
panic       = "panic(" STRING ")" NL
return      = "return" [ operand [ "," operand ] ] NL

if          = "if" cond "{" NL { statement }
              { "} else if" cond "{" NL { statement } }
              [ "} else {" NL { statement } ] "}" NL
cond        = test [ ( "||" | "&&" ) test ]
test        = operand [ ( "+" | "-" ) operand ] compare operand | operand
compare     = "==" | "!=" | "<" | ">" | "<=" | ">="
loop        = "loop {" NL { statement } "}" NL
for         = "for" NAME "in" operand ( ".." | "..=" ) operand "{" NL { statement } "}" NL
match       = "match" operand "{" NL { arm } "}" NL
arm         = ( operand | "_" ) "=>" ( "{" NL { statement } "}" | NAME "()" | FASM_LINE ) NL

type        = "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "i64" | "u64"
            | "str" | "&str" | "&" NAME | array
array       = "[" type ";" ( NUMBER | NAME ) "]"
target      = REGISTER | NAME | memory | field
operand     = REGISTER | NAME | NUMBER | "&" NAME | memory | field
memory      = [ "byte" | "word" | "dword" | "qword" ] "[" TEXT "]"
field       = [ ( "self" | NAME ) "." ] NAME [ "[" operand "]" ]
```

The restrictions in sections 5–14 apply in addition to the grammar.

# Core

## 0. Overview

`core` is the lowest library of Plang: text output, the end of a program, and dynamic memory. It is written in Plang and lies in `plang/core/`. Every file is merged with `use` (Transpilation, section 5.1), so only the files that a program names become part of it.

| File | Provides | Needs |
|---|---|---|
| `print.p` | `print`, `println` | — |
| `finish.p` | `finish`, `panic` with a string by name | `print.p`, which the program has to merge itself |
| `membox.p` | struct `Membox` | constant `MEMBOX_SIZE` |
| `dynamic_space.p` | struct `DynamicSpace`, instance `membox` | constants `MEMBOX_SIZE` and `DynamicSpaceMaxNumber`; merges `membox.p` |
| `table_core.p` | struct `TableCore`, instance `space` | the same constants; merges `dynamic_space.p` |

```rust
use "plang/core/print.p"
use "plang/core/finish.p"
use "plang/core/table_core.p"

define MEMBOX_SIZE 1024
define DynamicSpaceMaxNumber 16

fn main() {
    finish()
}
```

- The constants are defined by the program, with a decimal number, in the main file. They MAY stand after the `use` lines.
- The names `membox`, `space` and `new_line` are taken by the library, as are the names of its functions and structs. All names share one namespace.
- The functions of `core` are ordinary functions: locals are not kept across their calls (Transpilation, section 3).
- Sizes, positions and indexes MUST NOT be negative. This is not checked.
- Every file has an example in `examples/core/`. `examples/core/test.sh` rebuilds and verifies all of them.

### Memory model

Plang has no heap of the operating system. All dynamic memory is one static array, divided by three layers:

```
TableCore       rows and columns           knows the index of its block
    │
DynamicSpace    index → position, size     indexes do not change
    │
Membox          one array of bytes         positions change when a block is freed
```

1. Blocks lie next to each other without gaps. Freeing a block moves everything behind it down, so the memory is never fragmented, but freeing takes time in proportion to the bytes behind the block.
2. Therefore a **position** is valid only until the next `free`. A program keeps the **index** and asks for the position when it needs it.
3. New blocks are filled with zeros, as long as the program writes only inside its own blocks.
4. The array and the tables are reserved memory (Transpilation, section 13.3): they take no space in the executable.

A position is an offset in the array `data` of a `Membox`. To access a byte with a position held in a local or argument `at`:

```rust
byte [membox.data + at] = 'x'
movzx ret0, byte [membox.data + at]
```

The address for a system call or a function is `membox + 16 + at`, because `data` follows two fields of 8 bytes.

## 1. `print.p`

| Function | Effect |
|---|---|
| `print(msg: &str)` | writes the string to stdout |
| `println(msg: &str)` | writes the string and a line break |

- The string is passed as the address of bytes that end with a zero byte. Every global or local `let` string has this form.
- Text in quotes cannot be passed directly: `print("text")` does not work. Assign it to a string first.
- The length is counted on every call. If it is known, `os.write(1, msg, __msg_len)` is shorter.
- `println` makes two system calls. Errors of the system calls are ignored.
- The string `new_line` contains one line break and MAY be used by the program.

```rust
let hello: str = "hello"

fn main() {
    print(hello)
    println(hello)
    os.exit(0)
}
```

`hello` is global here. A local string is held in a register and is not kept after the first `print`.

Example: `examples/core/print`.

## 2. `finish.p`

| Function | Effect |
|---|---|
| `finish()` | ends the program with exit code 0 |
| `panic(msg: &str)` | writes the string and a line break to **stdout** and ends the program with exit code 1 |

`panic` exists in two forms that look alike:

| Form | Defined by | Output |
|---|---|---|
| `panic("text")` | the language (Transpilation, section 11.3) | stderr |
| `panic(name)` | `finish.p` | stdout |

The first form does not need `finish.p`. All other files of `core` use only this form.

Neither function calls destructors or frees anything.

Example: `examples/core/finish`.

## 3. `membox.p`: struct `Membox`

An array of bytes that hands out blocks from its beginning.

| Field | Meaning |
|---|---|
| `length: u64` | number of bytes in use; also the position of the next block |
| `size: u64` | number of bytes in total, `MEMBOX_SIZE` |
| `data: [u8; MEMBOX_SIZE]` | the bytes |

| Method | Result | Effect |
|---|---|---|
| `Membox.new()` | | an empty box |
| `alloc(size)` | position in `ret0` | adds a block at the end |
| `free(start, size)` | | removes `size` bytes at `start`, moves the bytes behind them down and fills the end with zeros |
| `copy(to, from, count)` | | copies bytes inside of `data`; the areas MUST NOT overlap |

| Situation | Message on stderr, exit code 1 |
|---|---|
| `alloc`: less than `size` bytes are free | `Out of dynamic space!` |
| `free`: the area does not lie inside the bytes in use | `Out of dynamic space!` |

- `Membox` does not remember its blocks: `free` accepts any area in use, also a part of a block.
- `copy` does not check its arguments.
- `is_it_possible_to_alloc_or_panic(size)` and `is_it_possible_to_free_or_panic(start, size)` make the checks and MAY be called on their own.
- Every `Membox` has the size `MEMBOX_SIZE`.

```rust
let box: Membox = Membox.new()
```
```rust
box.alloc(2)
box.alloc(3)
box.free(0, 2)      // the second block now begins at 0
```

Example: `examples/core/membox`.

## 4. `dynamic_space.p`: struct `DynamicSpace`

A table of blocks. It gives every block an index that stays the same while the block exists.

The file creates the instance `membox`, which holds the bytes of all blocks.

| Field | Meaning |
|---|---|
| `map` | position of each block, −1 for a free index |
| `sizes` | size of each block, 0 for a free index |
| `first_free` | the lowest free index |
| `length` | not used |

| Method | Result | Effect |
|---|---|---|
| `DynamicSpace.new()` | | an empty table for `DynamicSpaceMaxNumber` blocks |
| `alloc(size)` | index in `ret0` | creates a block with the lowest free index |
| `get_or_panic(i)` | position in `ret0`, size in `ret1` | |
| `free(i)` | | removes the block and corrects the positions of the others |
| `remove_or_panic(i)` | position in `ret0`, size in `ret1` | internal: removes only the entry in the table. The bytes stay in use, so programs call `free` |

| Situation | Message on stderr, exit code 1 |
|---|---|
| `alloc`: all indexes are in use; other methods: the index is too large | `Out of dynamic space max number` |
| `get_or_panic`, `free`: there is no block with this index | `Tried to get free area` |
| `alloc`: not enough bytes | `Out of dynamic space!` |

- A program MUST NOT have more than one `DynamicSpace`. All of them would share `membox`, and `free` corrects only its own table. A program that uses `table_core.p` already has the instance `space` and uses that one.
- For the same reason, a program MUST NOT call `membox.free` itself.
- The index of a freed block is given to a later block. An old copy of the index then refers to the new block, which cannot be detected.
- `alloc` and `free` take time in proportion to `DynamicSpaceMaxNumber`.

```rust
let blocks: DynamicSpace = DynamicSpace.new()
```
```rust
let index: i64 = blocks.alloc(5)
blocks.get_or_panic(index)
let at: i64 = ret0
byte [membox.data + at] = 'x'
```

Example: `examples/core/dynamic_space`.

## 5. `table_core.p`: struct `TableCore`

A table of bytes with a fixed number of rows and columns, stored row by row in one block. It is the base for the structures of the library `collection`.

The file creates the instance `space`, which holds the blocks of all tables. Programs MAY use it for their own blocks.

| Field | Meaning |
|---|---|
| `space_index: u64` | index of the block in `space` |
| `width: u64` | bytes in a row |
| `height: u64` | number of rows |
| `exists: u64` | 1, or 0 after `destroy` |

Programs MAY read `width` and `height`, but MUST NOT change any field.

| Method | Result | Effect |
|---|---|---|
| `TableCore.new(width, height)` | | a table filled with zeros |
| `get_row_start(row)` | position in `ret0` | |
| `resize(width, height)` | | changes the size and keeps the contents |
| `sized_copy(width, height)` | pointer in `ret0` | creates a copy with another size |
| `write_row(row, from, count)` | | copies `count` bytes at the position `from` to the beginning of a row |
| `copy_row(target, row, count)` | | copies the first `count` bytes of a row to the same row of the table `target` |
| `destroy()` | | frees the block (Transpilation, section 13.4) |

| Situation | Message on stderr, exit code 1 |
|---|---|
| `get_row_start`, `write_row`, `copy_row`: the row does not exist | `Out of table` |
| `destroy`, `resize`: the table is already destroyed | `Table is destroyed` |
| `new`, `sized_copy`, `resize`: no free index or not enough bytes | the messages of `DynamicSpace` |

- The byte in row `r` and column `c` has the position `get_row_start(r) + c`. Columns are not checked: a column of `width` or more is a byte of the next row or block. `write_row` and `copy_row` do not check `count` either.
- `resize` and `sized_copy` cut off rows and columns that do not fit, and fill new ones with zeros.
- During `resize` the old and the new table are both in memory. It needs `width * height` free bytes for the new size and one free index.
- `sized_copy` returns the address of one static instance. The next call of `sized_copy` or `resize`, for any table, overwrites it. The block stays in use, so the fields have to be copied to another instance, as `resize` does, or the copy destroyed.
- Every table that is no longer needed MUST be destroyed, otherwise its block stays in use.

```rust
let table: TableCore = TableCore.new(8, 2)
```
```rust
let at: i64 = table.get_row_start(1)
at += 3
byte [membox.data + at] = 'x'
table.resize(16, 4)
table.destroy()
```

Example: `examples/core/table_core`.
