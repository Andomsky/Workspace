pluginManagement {
    repositories {
        google()
        // Официальное зеркало Maven Central от Google. Сам Central из облачной среды
        // часто отвечает 429 (лимит запросов по IP), поэтому зеркало стоит первым.
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        mavenCentral()
    }
}

rootProject.name = "Exchequer"
include(":app")
