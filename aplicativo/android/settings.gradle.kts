pluginManagement {
    repositories {
        google()
        // O espelho do Maven Central no Google: o original recusa redes muito divididas, como a do GitHub.
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
    repositories {
        google()
        // O espelho do Maven Central no Google: o original recusa redes muito divididas, como a do GitHub.
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        mavenCentral()
    }
}
rootProject.name = "silvea"
include(":app")
