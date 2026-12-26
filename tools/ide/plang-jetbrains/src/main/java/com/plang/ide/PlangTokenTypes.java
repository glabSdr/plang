package com.plang.ide;

import com.intellij.psi.tree.IElementType;
import com.intellij.psi.tree.IFileElementType;
import com.intellij.psi.tree.TokenSet;

public class PlangTokenTypes {

    // Basic tokens
    public static final IElementType COMMENT =
            new PlangElementType("COMMENT");
    public static final IElementType KEYWORD =
            new PlangElementType("KEYWORD");
    public static final IElementType TYPE =
            new PlangElementType("TYPE");
    public static final IElementType REGISTER =
            new PlangElementType("REGISTER");
    public static final IElementType SYSCALL =
            new PlangElementType("SYSCALL");
    public static final IElementType STRING =
            new PlangElementType("STRING");
    public static final IElementType NUMBER =
            new PlangElementType("NUMBER");
    public static final IElementType FUNCTION_NAME =
            new PlangElementType("FUNCTION_NAME");
    public static final IElementType OPERATOR =
            new PlangElementType("OPERATOR");
    public static final IElementType IDENTIFIER =
            new PlangElementType("IDENTIFIER");
    public static final IElementType DIRECTIVE =
            new PlangElementType("DIRECTIVE");

    // Punctuation
    public static final IElementType LPAREN =
            new PlangElementType("LPAREN");
    public static final IElementType RPAREN =
            new PlangElementType("RPAREN");
    public static final IElementType LBRACE =
            new PlangElementType("LBRACE");
    public static final IElementType RBRACE =
            new PlangElementType("RBRACE");
    public static final IElementType LBRACKET =
            new PlangElementType("LBRACKET");
    public static final IElementType RBRACKET =
            new PlangElementType("RBRACKET");
    public static final IElementType COMMA =
            new PlangElementType("COMMA");
    public static final IElementType COLON =
            new PlangElementType("COLON");
    public static final IElementType SEMICOLON =
            new PlangElementType("SEMICOLON");
    public static final IElementType DOT =
            new PlangElementType("DOT");

    public static final IElementType WHITESPACE =
            new PlangElementType("WHITESPACE");
    public static final IElementType NEWLINE =
            new PlangElementType("NEWLINE");
    public static final IElementType BAD_CHARACTER =
            new PlangElementType("BAD_CHARACTER");

    // File element
    public static final IFileElementType FILE =
            new IFileElementType(PlangLanguage.INSTANCE);

    // Token sets
    public static final TokenSet COMMENTS = TokenSet.create(COMMENT);
    public static final TokenSet STRINGS = TokenSet.create(STRING);
    public static final TokenSet WHITESPACES = TokenSet.create(WHITESPACE, NEWLINE);
}
