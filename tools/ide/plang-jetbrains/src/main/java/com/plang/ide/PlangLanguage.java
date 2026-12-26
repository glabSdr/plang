package com.plang.ide;

import com.intellij.lang.Language;

public class PlangLanguage extends Language {
    public static final PlangLanguage INSTANCE = new PlangLanguage();

    private PlangLanguage() {
        super("Plang");
    }
}
