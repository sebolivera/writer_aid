import com.android.build.api.dsl.CommonExtension
import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.tasks.KotlinJvmCompile

buildscript {
    repositories {
        google()
        mavenCentral()
    }
    dependencies {
        classpath("com.android.tools.build:gradle:9.3.1")
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.2.10")
    }
}

allprojects {
    repositories {
        google()
        mavenCentral()
    }
}

// Tauri's Android library and the plugins' Android projects live in the cargo registry:
// their build output goes to build/<name> here, never next to their sources.
// Every module compiles for Java 17 (the libraries ask for Java 8, which JDK 21 warns about).
subprojects {
    if (!projectDir.toPath().normalize().startsWith(rootDir.toPath().normalize())) {
        layout.buildDirectory.set(rootProject.layout.buildDirectory.dir(name))
    }
    afterEvaluate {
        extensions.findByType(CommonExtension::class.java)?.compileOptions?.apply {
            sourceCompatibility = JavaVersion.VERSION_17
            targetCompatibility = JavaVersion.VERSION_17
        }
    }
    tasks.withType(KotlinJvmCompile::class.java).configureEach {
        compilerOptions.jvmTarget.set(JvmTarget.JVM_17)
    }
}

tasks.register("clean").configure {
    delete("build")
}
