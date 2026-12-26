package com.plang.ide;

import com.intellij.openapi.editor.colors.TextAttributesKey;
import com.intellij.openapi.fileTypes.SyntaxHighlighter;
import com.intellij.openapi.options.colors.AttributesDescriptor;
import com.intellij.openapi.options.colors.ColorDescriptor;
import com.intellij.openapi.options.colors.ColorSettingsPage;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.annotations.Nullable;

import javax.swing.*;
import java.util.Map;

public class PlangColorSettingsPage implements ColorSettingsPage {

    private static final AttributesDescriptor[] DESCRIPTORS = {
            new AttributesDescriptor("Comment", PlangSyntaxHighlighter.COMMENT_ATTR),
            new AttributesDescriptor("Keyword", PlangSyntaxHighlighter.KEYWORD_ATTR),
            new AttributesDescriptor("Type", PlangSyntaxHighlighter.TYPE_ATTR),
            new AttributesDescriptor("Register", PlangSyntaxHighlighter.REGISTER_ATTR),
            new AttributesDescriptor("System call", PlangSyntaxHighlighter.SYSCALL_ATTR),
            new AttributesDescriptor("String", PlangSyntaxHighlighter.STRING_ATTR),
            new AttributesDescriptor("Number", PlangSyntaxHighlighter.NUMBER_ATTR),
            new AttributesDescriptor("Function name", PlangSyntaxHighlighter.FUNCTION_NAME_ATTR),
            new AttributesDescriptor("Operator", PlangSyntaxHighlighter.OPERATOR_ATTR),
            new AttributesDescriptor("Identifier", PlangSyntaxHighlighter.IDENTIFIER_ATTR),
            new AttributesDescriptor("Directive", PlangSyntaxHighlighter.DIRECTIVE_ATTR),
            new AttributesDescriptor("Braces", PlangSyntaxHighlighter.BRACES_ATTR),
            new AttributesDescriptor("Brackets", PlangSyntaxHighlighter.BRACKETS_ATTR),
            new AttributesDescriptor("Parentheses", PlangSyntaxHighlighter.PARENTHESES_ATTR),
    };

    @Nullable
    @Override
    public Icon getIcon() {
        return PlangIcons.FILE;
    }

    @NotNull
    @Override
    public SyntaxHighlighter getHighlighter() {
        return new PlangSyntaxHighlighter();
    }

    @NotNull
    @Override
    public String getDemoText() {
        return """
                // Hello World in plang
                use "include/linux/syscall.inc"

                fn print(r0: &String, r1: u64) {
                    os.write(1, r0, r1)
                }

                struct Message {
                    text: db
                    len: u64
                }

                entry main {
                    let msg: db = "Hello, World!", 10
                    let msg_len: u64 = msg.len()

                    let greeting: Message {
                        text: &"Hi there"
                        len: 8
                    }

                    print(&msg, msg_len)

                    ret0 -> 0x3C    // sys_exit
                    r0 -> 0         // exit code
                    os.exit(r0)
                }
                """;
    }

    @Nullable
    @Override
    public Map<String, TextAttributesKey> getAdditionalHighlightingTagToDescriptorMap() {
        return null;
    }

    @Override
    public AttributesDescriptor @NotNull [] getAttributeDescriptors() {
        return DESCRIPTORS;
    }

    @Override
    public ColorDescriptor @NotNull [] getColorDescriptors() {
        return ColorDescriptor.EMPTY_ARRAY;
    }

    @NotNull
    @Override
    public String getDisplayName() {
        return "Plang";
    }
}
