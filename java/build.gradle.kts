plugins { `java-library` }

group = "ac.tachi.rgi"
version = "0.1.0"

java { toolchain.languageVersion.set(JavaLanguageVersion.of(17)) }
repositories { mavenCentral() }
dependencies {
    api("com.fasterxml.jackson.core:jackson-databind:2.20.1")
    val brotli = "com.aayushatharva.brotli4j"
    implementation(platform("$brotli:all:1.23.0"))
    implementation("$brotli:brotli4j")
    val os = when {
        System.getProperty("os.name").startsWith("Mac") -> "osx"
        System.getProperty("os.name").startsWith("Windows") -> "windows"
        else -> "linux"
    }
    val arch = when (val cpu = System.getProperty("os.arch")) {
        "amd64" -> "x86_64"
        "arm64" -> "aarch64"
        "arm" -> "armv7"
        else -> cpu
    }
    runtimeOnly("$brotli:native-${providers.gradleProperty("brotliPlatform").getOrElse("$os-$arch")}")
    testImplementation(platform("org.junit:junit-bom:6.0.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.test { useJUnitPlatform() }
