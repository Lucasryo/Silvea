plugins {
    alias(libs.plugins.android)
    alias(libs.plugins.compose)
    alias(libs.plugins.serializacao)
}

/** Onde as clínicas ficam. A senha vai para este endereço: ele nunca é adivinhado. */
val dominio: String = providers.gradleProperty("silvea.dominio").getOrElse("")

android {
    namespace = "app.silvea"
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    buildToolsVersion = "37.0.0"

    defaultConfig {
        applicationId = "app.silvea"
        minSdk = 28
        targetSdk = 37
        versionCode = 1
        versionName = "0.1"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildTypes {
        debug {
            applicationIdSuffix = ".teste"
            // `adb reverse tcp:8081 tcp:8081` traz o servidor de exemplo para dentro do aparelho.
            buildConfigField("String", "DOMINIO", "\"localhost:8081\"")
            buildConfigField("String", "ESQUEMA", "\"http\"")
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "regras.pro")
            buildConfigField("String", "DOMINIO", "\"$dominio\"")
            buildConfigField("String", "ESQUEMA", "\"https\"")
        }
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    testOptions {
        unitTests.isIncludeAndroidResources = true
        unitTests.all {
            it.systemProperty("roborazzi.test.record", "true")
            // O Robolectric busca o Android dele por conta própria: que venha do mesmo espelho.
            it.systemProperty("robolectric.dependency.repo.id", "espelho")
            it.systemProperty("robolectric.dependency.repo.url", "https://maven-central.storage-download.googleapis.com/maven2")
        }
        animationsDisabled = true
    }
    lint {
        warningsAsErrors = true
        // Versão nova de biblioteca não pode derrubar a conferência de quem não mexeu nela.
        disable += setOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
    }
    packaging.resources.excludes += setOf("META-INF/*.version", "META-INF/LICENSE*", "DebugProbesKt.bin")
}

kotlin {
    compilerOptions {
        allWarningsAsErrors = true
    }
}

// Versão de loja sem endereço mandaria a senha das pessoas para lugar nenhum, ou para um endereço de outro dono.
tasks.matching { it.name == "preReleaseBuild" }.configureEach {
    val falta = dominio.isBlank()
    doFirst { check(!falta) { "Diga o endereço das clínicas: -Psilvea.dominio=exemplo.com.br" } }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.foundation)
    implementation(libs.compose.animation)
    implementation(libs.compose.ui)
    implementation(libs.activity.compose)
    implementation(libs.lifecycle.compose)
    implementation(libs.lifecycle.viewmodel)
    implementation(libs.webkit)
    implementation(libs.biometric)
    implementation(libs.splash)
    implementation(libs.okhttp)
    implementation(libs.json)
    implementation(libs.corrotinas)

    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
    testImplementation(libs.roborazzi)
    testImplementation(libs.roborazzi.compose)
    testImplementation(libs.compose.teste)
    testImplementation(libs.corrotinas.teste)
    testImplementation(libs.okhttp.falso)
    debugImplementation(platform(libs.compose.bom))
    debugImplementation(libs.compose.teste.manifesto)

    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.teste)
    androidTestImplementation(libs.ext.junit)
    androidTestImplementation(libs.uiautomator)
}
