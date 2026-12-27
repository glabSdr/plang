package com.plang.ide;

import com.intellij.lexer.LexerBase;
import com.intellij.psi.tree.IElementType;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.annotations.Nullable;

import java.util.Set;

public class PlangLexer extends LexerBase {

    private static final Set<String> KEYWORDS = Set.of(
            "fn", "let", "struct", "use", "if", "else", "loop", "while", "for", "in",
            "return", "match", "pub", "mut", "const", "static", "break", "continue",
            "entry", "end", "struc", "namespace", "main", "true", "false",
            "impl", "self", "Self"
    );

    private static final Set<String> TYPES = Set.of(
            "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64",
            "str", "String", "bool", "usize", "isize", "f32", "f64",
            "db", "dw", "dd", "dq", "rb", "rw", "rd", "rq"
    );

    private static final Set<String> REGISTERS = Set.of(
            "r0", "r1", "r2", "r3", "r4", "r5",
            "ret0", "ret1",
            "l0", "l1", "l2", "l3",
            "rax", "rbx", "rcx", "rdx", "rdi", "rsi", "rbp", "rsp",
            "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
            "eax", "ebx", "ecx", "edx", "edi", "esi", "ebp", "esp",
            "al", "bl", "cl", "dl", "ah", "bh", "ch", "dh",
            "ax", "bx", "cx", "dx"
    );

    private static final Set<String> DIRECTIVES = Set.of(
            "include", "format", "section", "segment", "macro", "endm",
            "align", "org", "virtual", "display"
    );

    private CharSequence buffer;
    private int bufferEnd;
    private int tokenStart;
    private int tokenEnd;
    private IElementType tokenType;

    @Override
    public void start(@NotNull CharSequence buffer, int startOffset, int endOffset, int initialState) {
        this.buffer = buffer;
        this.bufferEnd = endOffset;
        this.tokenStart = startOffset;
        this.tokenEnd = startOffset;
        this.tokenType = null;
        advance();
    }

    @Override
    public int getState() {
        return 0;
    }

    @Nullable
    @Override
    public IElementType getTokenType() {
        return tokenType;
    }

    @Override
    public int getTokenStart() {
        return tokenStart;
    }

    @Override
    public int getTokenEnd() {
        return tokenEnd;
    }

    @Override
    public void advance() {
        tokenStart = tokenEnd;

        if (tokenStart >= bufferEnd) {
            tokenType = null;
            return;
        }

        char c = buffer.charAt(tokenStart);

        // Newline
        if (c == '\n') {
            tokenEnd = tokenStart + 1;
            tokenType = PlangTokenTypes.NEWLINE;
            return;
        }

        // Whitespace
        if (Character.isWhitespace(c)) {
            tokenEnd = tokenStart + 1;
            while (tokenEnd < bufferEnd && buffer.charAt(tokenEnd) != '\n'
                    && Character.isWhitespace(buffer.charAt(tokenEnd))) {
                tokenEnd++;
            }
            tokenType = PlangTokenTypes.WHITESPACE;
            return;
        }

        // Line comment //
        if (c == '/' && tokenStart + 1 < bufferEnd && buffer.charAt(tokenStart + 1) == '/') {
            tokenEnd = tokenStart + 2;
            while (tokenEnd < bufferEnd && buffer.charAt(tokenEnd) != '\n') {
                tokenEnd++;
            }
            tokenType = PlangTokenTypes.COMMENT;
            return;
        }

        // String literal
        if (c == '"') {
            tokenEnd = tokenStart + 1;
            while (tokenEnd < bufferEnd) {
                char sc = buffer.charAt(tokenEnd);
                if (sc == '\\' && tokenEnd + 1 < bufferEnd) {
                    tokenEnd += 2; // skip escaped char
                    continue;
                }
                if (sc == '"') {
                    tokenEnd++;
                    break;
                }
                if (sc == '\n') break; // unterminated
                tokenEnd++;
            }
            tokenType = PlangTokenTypes.STRING;
            return;
        }

        // Character literal
        if (c == '\'' && tokenStart + 2 < bufferEnd) {
            tokenEnd = tokenStart + 1;
            if (buffer.charAt(tokenEnd) == '\\' && tokenEnd + 2 < bufferEnd) {
                tokenEnd += 2;
            } else {
                tokenEnd++;
            }
            if (tokenEnd < bufferEnd && buffer.charAt(tokenEnd) == '\'') {
                tokenEnd++;
                tokenType = PlangTokenTypes.STRING;
                return;
            }
            // Not a char literal, fall through
            tokenEnd = tokenStart;
        }

        // Number
        if (Character.isDigit(c)) {
            tokenEnd = tokenStart;
            if (c == '0' && tokenEnd + 1 < bufferEnd) {
                char next = buffer.charAt(tokenEnd + 1);
                if (next == 'x' || next == 'X' || next == 'b' || next == 'B'
                        || next == 'o' || next == 'O') {
                    tokenEnd += 2;
                    while (tokenEnd < bufferEnd && isHexDigitOrUnderscore(buffer.charAt(tokenEnd))) {
                        tokenEnd++;
                    }
                    tokenType = PlangTokenTypes.NUMBER;
                    return;
                }
            }
            while (tokenEnd < bufferEnd && (Character.isDigit(buffer.charAt(tokenEnd))
                    || buffer.charAt(tokenEnd) == '_')) {
                tokenEnd++;
            }
            tokenType = PlangTokenTypes.NUMBER;
            return;
        }

        // Two-char operators
        if (tokenStart + 1 < bufferEnd) {
            String two = "" + c + buffer.charAt(tokenStart + 1);
            if (two.equals("->") || two.equals("=>") || two.equals("::")
                    || two.equals("==") || two.equals("!=") || two.equals("<=")
                    || two.equals(">=") || two.equals("<<") || two.equals(">>")
                    || two.equals("+=") || two.equals("-=") || two.equals("*=")
                    || two.equals("/=") || two.equals("..")) {
                tokenEnd = tokenStart + 2;
                tokenType = PlangTokenTypes.OPERATOR;
                return;
            }
        }

        // Punctuation
        switch (c) {
            case '(':
                tokenEnd = tokenStart + 1;
                tokenType = PlangTokenTypes.LPAREN;
                return;
            case ')':
                tokenEnd = tokenStart + 1;
                tokenType = PlangTokenTypes.RPAREN;
                return;
            case '{':
                tokenEnd = tokenStart + 1;
                tokenType = PlangTokenTypes.LBRACE;
                return;
            case '}':
                tokenEnd = tokenStart + 1;
                tokenType = PlangTokenTypes.RBRACE;
                return;
            case '[':
                tokenEnd = tokenStart + 1;
                tokenType = PlangTokenTypes.LBRACKET;
                return;
            case ']':
                tokenEnd = tokenStart + 1;
                tokenType = PlangTokenTypes.RBRACKET;
                return;
            case ',':
                tokenEnd = tokenStart + 1;
                tokenType = PlangTokenTypes.COMMA;
                return;
            case ';':
                tokenEnd = tokenStart + 1;
                tokenType = PlangTokenTypes.SEMICOLON;
                return;
        }

        // Single-char operators
        if (c == '=' || c == '+' || c == '-' || c == '*' || c == '/'
                || c == '!' || c == '<' || c == '>' || c == '&'
                || c == '|' || c == '^' || c == '~' || c == '%') {
            tokenEnd = tokenStart + 1;
            tokenType = PlangTokenTypes.OPERATOR;
            return;
        }

        // Colon
        if (c == ':') {
            tokenEnd = tokenStart + 1;
            tokenType = PlangTokenTypes.COLON;
            return;
        }

        // Dot — check for os.xxx syscall pattern or .len()
        if (c == '.') {
            tokenEnd = tokenStart + 1;
            tokenType = PlangTokenTypes.DOT;
            return;
        }

        // Identifier or keyword
        if (Character.isLetter(c) || c == '_') {
            tokenEnd = tokenStart + 1;
            while (tokenEnd < bufferEnd && (Character.isLetterOrDigit(buffer.charAt(tokenEnd))
                    || buffer.charAt(tokenEnd) == '_')) {
                tokenEnd++;
            }
            String word = buffer.subSequence(tokenStart, tokenEnd).toString();

            // Check for os.xxx syscall: "os" followed by "."
            if (word.equals("os") && tokenEnd < bufferEnd && buffer.charAt(tokenEnd) == '.') {
                int dotPos = tokenEnd;
                tokenEnd++; // skip dot
                while (tokenEnd < bufferEnd && (Character.isLetterOrDigit(buffer.charAt(tokenEnd))
                        || buffer.charAt(tokenEnd) == '_')) {
                    tokenEnd++;
                }
                tokenType = PlangTokenTypes.SYSCALL;
                return;
            }

            // Classify word
            if (KEYWORDS.contains(word)) {
                tokenType = PlangTokenTypes.KEYWORD;
            } else if (TYPES.contains(word)) {
                tokenType = PlangTokenTypes.TYPE;
            } else if (REGISTERS.contains(word)) {
                tokenType = PlangTokenTypes.REGISTER;
            } else if (DIRECTIVES.contains(word)) {
                tokenType = PlangTokenTypes.DIRECTIVE;
            } else if (tokenEnd < bufferEnd && buffer.charAt(tokenEnd) == '(') {
                // Identifier followed by ( => function name
                tokenType = PlangTokenTypes.FUNCTION_NAME;
            } else if (Character.isUpperCase(word.charAt(0))) {
                // Starts with uppercase => likely a type/struct name
                tokenType = PlangTokenTypes.TYPE;
            } else {
                tokenType = PlangTokenTypes.IDENTIFIER;
            }
            return;
        }

        // Bad character (fallback)
        tokenEnd = tokenStart + 1;
        tokenType = PlangTokenTypes.BAD_CHARACTER;
    }

    @NotNull
    @Override
    public CharSequence getBufferSequence() {
        return buffer;
    }

    @Override
    public int getBufferEnd() {
        return bufferEnd;
    }

    private boolean isHexDigitOrUnderscore(char c) {
        return Character.isDigit(c) || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F') || c == '_';
    }
}
