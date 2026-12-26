package com.plang.ide;

import com.intellij.extapi.psi.PsiFileBase;
import com.intellij.openapi.fileTypes.FileType;
import com.intellij.psi.FileViewProvider;
import org.jetbrains.annotations.NotNull;

public class PlangFile extends PsiFileBase {
    public PlangFile(@NotNull FileViewProvider viewProvider) {
        super(viewProvider, PlangLanguage.INSTANCE);
    }

    @NotNull
    @Override
    public FileType getFileType() {
        return PlangFileType.INSTANCE;
    }

    @Override
    public String toString() {
        return "Plang File";
    }
}
