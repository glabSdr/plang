package com.plang.ide;

import com.intellij.lexer.Lexer;
import com.intellij.openapi.editor.DefaultLanguageHighlighterColors;
import com.intellij.openapi.editor.HighlighterColors;
import com.intellij.openapi.editor.colors.TextAttributesKey;
import com.intellij.openapi.fileTypes.SyntaxHighlighterBase;
import com.intellij.psi.tree.IElementType;
import org.jetbrains.annotations.NotNull;

import static com.intellij.openapi.editor.colors.TextAttributesKey.createTextAttributesKey;

public class PlangSyntaxHighlighter extends SyntaxHighlighterBase {

    public static final TextAttributesKey COMMENT_ATTR =
            createTextAttributesKey("PLANG_COMMENT", DefaultLanguageHighlighterColors.LINE_COMMENT);
    public static final TextAttributesKey KEYWORD_ATTR =
            createTextAttributesKey("PLANG_KEYWORD", DefaultLanguageHighlighterColors.KEYWORD);
    public static final TextAttributesKey TYPE_ATTR =
            createTextAttributesKey("PLANG_TYPE", DefaultLanguageHighlighterColors.CLASS_NAME);
    public static final TextAttributesKey REGISTER_ATTR =
            createTextAttributesKey("PLANG_REGISTER", DefaultLanguageHighlighterColors.CONSTANT);
    public static final TextAttributesKey SYSCALL_ATTR =
            createTextAttributesKey("PLANG_SYSCALL", DefaultLanguageHighlighterColors.STATIC_METHOD);
    public static final TextAttributesKey STRING_ATTR =
            createTextAttributesKey("PLANG_STRING", DefaultLanguageHighlighterColors.STRING);
    public static final TextAttributesKey NUMBER_ATTR =
            createTextAttributesKey("PLANG_NUMBER", DefaultLanguageHighlighterColors.NUMBER);
    public static final TextAttributesKey FUNCTION_NAME_ATTR =
            createTextAttributesKey("PLANG_FUNCTION_NAME", DefaultLanguageHighlighterColors.FUNCTION_CALL);
    public static final TextAttributesKey OPERATOR_ATTR =
            createTextAttributesKey("PLANG_OPERATOR", DefaultLanguageHighlighterColors.OPERATION_SIGN);
    public static final TextAttributesKey IDENTIFIER_ATTR =
            createTextAttributesKey("PLANG_IDENTIFIER", DefaultLanguageHighlighterColors.IDENTIFIER);
    public static final TextAttributesKey DIRECTIVE_ATTR =
            createTextAttributesKey("PLANG_DIRECTIVE", DefaultLanguageHighlighterColors.METADATA);
    public static final TextAttributesKey BRACES_ATTR =
            createTextAttributesKey("PLANG_BRACES", DefaultLanguageHighlighterColors.BRACES);
    public static final TextAttributesKey BRACKETS_ATTR =
            createTextAttributesKey("PLANG_BRACKETS", DefaultLanguageHighlighterColors.BRACKETS);
    public static final TextAttributesKey PARENTHESES_ATTR =
            createTextAttributesKey("PLANG_PARENTHESES", DefaultLanguageHighlighterColors.PARENTHESES);
    public static final TextAttributesKey COMMA_ATTR =
            createTextAttributesKey("PLANG_COMMA", DefaultLanguageHighlighterColors.COMMA);
    public static final TextAttributesKey DOT_ATTR =
            createTextAttributesKey("PLANG_DOT", DefaultLanguageHighlighterColors.DOT);
    public static final TextAttributesKey COLON_ATTR =
            createTextAttributesKey("PLANG_COLON", DefaultLanguageHighlighterColors.OPERATION_SIGN);
    public static final TextAttributesKey SEMICOLON_ATTR =
            createTextAttributesKey("PLANG_SEMICOLON", DefaultLanguageHighlighterColors.SEMICOLON);
    public static final TextAttributesKey BAD_CHARACTER_ATTR =
            createTextAttributesKey("PLANG_BAD_CHARACTER", HighlighterColors.BAD_CHARACTER);

    private static final TextAttributesKey[] COMMENT_KEYS = {COMMENT_ATTR};
    private static final TextAttributesKey[] KEYWORD_KEYS = {KEYWORD_ATTR};
    private static final TextAttributesKey[] TYPE_KEYS = {TYPE_ATTR};
    private static final TextAttributesKey[] REGISTER_KEYS = {REGISTER_ATTR};
    private static final TextAttributesKey[] SYSCALL_KEYS = {SYSCALL_ATTR};
    private static final TextAttributesKey[] STRING_KEYS = {STRING_ATTR};
    private static final TextAttributesKey[] NUMBER_KEYS = {NUMBER_ATTR};
    private static final TextAttributesKey[] FUNCTION_NAME_KEYS = {FUNCTION_NAME_ATTR};
    private static final TextAttributesKey[] OPERATOR_KEYS = {OPERATOR_ATTR};
    private static final TextAttributesKey[] IDENTIFIER_KEYS = {IDENTIFIER_ATTR};
    private static final TextAttributesKey[] DIRECTIVE_KEYS = {DIRECTIVE_ATTR};
    private static final TextAttributesKey[] BRACES_KEYS = {BRACES_ATTR};
    private static final TextAttributesKey[] BRACKETS_KEYS = {BRACKETS_ATTR};
    private static final TextAttributesKey[] PARENTHESES_KEYS = {PARENTHESES_ATTR};
    private static final TextAttributesKey[] COMMA_KEYS = {COMMA_ATTR};
    private static final TextAttributesKey[] DOT_KEYS = {DOT_ATTR};
    private static final TextAttributesKey[] COLON_KEYS = {COLON_ATTR};
    private static final TextAttributesKey[] SEMICOLON_KEYS = {SEMICOLON_ATTR};
    private static final TextAttributesKey[] BAD_CHARACTER_KEYS = {BAD_CHARACTER_ATTR};
    private static final TextAttributesKey[] EMPTY_KEYS = {};

    @NotNull
    @Override
    public Lexer getHighlightingLexer() {
        return new PlangLexer();
    }

    @Override
    public TextAttributesKey @NotNull [] getTokenHighlights(IElementType tokenType) {
        if (tokenType == PlangTokenTypes.COMMENT) return COMMENT_KEYS;
        if (tokenType == PlangTokenTypes.KEYWORD) return KEYWORD_KEYS;
        if (tokenType == PlangTokenTypes.TYPE) return TYPE_KEYS;
        if (tokenType == PlangTokenTypes.REGISTER) return REGISTER_KEYS;
        if (tokenType == PlangTokenTypes.SYSCALL) return SYSCALL_KEYS;
        if (tokenType == PlangTokenTypes.STRING) return STRING_KEYS;
        if (tokenType == PlangTokenTypes.NUMBER) return NUMBER_KEYS;
        if (tokenType == PlangTokenTypes.FUNCTION_NAME) return FUNCTION_NAME_KEYS;
        if (tokenType == PlangTokenTypes.OPERATOR) return OPERATOR_KEYS;
        if (tokenType == PlangTokenTypes.IDENTIFIER) return IDENTIFIER_KEYS;
        if (tokenType == PlangTokenTypes.DIRECTIVE) return DIRECTIVE_KEYS;
        if (tokenType == PlangTokenTypes.LBRACE || tokenType == PlangTokenTypes.RBRACE) return BRACES_KEYS;
        if (tokenType == PlangTokenTypes.LBRACKET || tokenType == PlangTokenTypes.RBRACKET) return BRACKETS_KEYS;
        if (tokenType == PlangTokenTypes.LPAREN || tokenType == PlangTokenTypes.RPAREN) return PARENTHESES_KEYS;
        if (tokenType == PlangTokenTypes.COMMA) return COMMA_KEYS;
        if (tokenType == PlangTokenTypes.DOT) return DOT_KEYS;
        if (tokenType == PlangTokenTypes.COLON) return COLON_KEYS;
        if (tokenType == PlangTokenTypes.SEMICOLON) return SEMICOLON_KEYS;
        if (tokenType == PlangTokenTypes.BAD_CHARACTER) return BAD_CHARACTER_KEYS;
        return EMPTY_KEYS;
    }
}
