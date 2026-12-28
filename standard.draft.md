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
2. Compactness. The compiler and the files produced as a result of compilation must be as space-efficient as possible in terms of disk usage.
3. Memory. The language aims to use static data structures and to maximize the use of pointers, rather than manipulating the data itself.
4. Controllable Level of Abstraction. A user of the language can freely choose the level of abstraction above the hardware in any part of their program.
5. Rust Compatibility. A program written in Plang can be used in a Rust project. A library, crate, or module written in Rust can be used in a Plang project.

# The goals described above lead to the following structure of the standard:
1. Reduced fasm2 — describes the properties inherited from the parent project.
2. Transpilation—describes the language syntax, the linking process, and the conversion of high-level code into assembly instructions.
3. Memory Structure—describes Plang’s memory organization and the structure of the `core` library.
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
