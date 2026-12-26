package com.plang.ide;

import com.intellij.openapi.fileTypes.LanguageFileType;
import com.intellij.openapi.util.IconLoader;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.annotations.Nullable;

import javax.swing.*;

public class PlangFileType extends LanguageFileType {
    public static final PlangFileType INSTANCE = new PlangFileType();

    private PlangFileType() {
        super(PlangLanguage.INSTANCE);
    }

    @NotNull
    @Override
    public String getName() {
        return "Plang";
    }

    @NotNull
    @Override
    public String getDescription() {
        return "Plang assembly language file";
    }

    @NotNull
    @Override
    public String getDefaultExtension() {
        return "p";
    }

    @Nullable
    @Override
    public Icon getIcon() {
        return PlangIcons.FILE;
    }
}
