package com.plang.ide;

import com.intellij.psi.tree.IElementType;
import org.jetbrains.annotations.NotNull;

public class PlangElementType extends IElementType {
    public PlangElementType(@NotNull String debugName) {
        super(debugName, PlangLanguage.INSTANCE);
    }
}
