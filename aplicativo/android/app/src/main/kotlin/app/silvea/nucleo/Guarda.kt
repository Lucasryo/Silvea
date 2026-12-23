package app.silvea.nucleo

import android.content.Context
import androidx.core.content.edit

/** O que fica no celular: a clínica e a escolha da digital. Nada de paciente, nem senha. */
class Guarda(context: Context) {
    private val p = context.getSharedPreferences("silvea", Context.MODE_PRIVATE)
    var clinica: String?
        get() = p.getString("clinica", null)
        set(v) = p.edit { putString("clinica", v) }

    /** Nulo enquanto a pessoa não escolheu. */
    var digital: Boolean?
        get() = if (p.contains("digital")) p.getBoolean("digital", false) else null
        set(v) = p.edit { if (v == null) remove("digital") else putBoolean("digital", v) }
}
