#!/usr/bin/env python3
import os
import glob
import sys

def patch_android_manifest():
    manifests = glob.glob("src-tauri/gen/android/**/AndroidManifest.xml", recursive=True)
    if not manifests:
        print("Warning: No AndroidManifest.xml found under src-tauri/gen/android")
        return False

    for manifest_path in manifests:
        print(f"Patching AndroidManifest at: {manifest_path}")
        with open(manifest_path, "r", encoding="utf-8") as f:
            content = f.read()

        # 1. Add tools namespace if missing
        if "xmlns:tools=" not in content:
            content = content.replace("<manifest ", '<manifest xmlns:tools="http://schemas.android.com/tools" ')

        # 2. Add required permissions for public storage & notifications
        permissions = [
            "android.permission.INTERNET",
            "android.permission.READ_EXTERNAL_STORAGE",
            "android.permission.WRITE_EXTERNAL_STORAGE",
            "android.permission.MANAGE_EXTERNAL_STORAGE",
            "android.permission.POST_NOTIFICATIONS",
        ]

        for perm in permissions:
            if perm not in content:
                perm_tag = f'    <uses-permission android:name="{perm}" tools:ignore="ScopedStorage" />\n'
                content = content.replace("<application", perm_tag + "    <application")

        # 3. Request legacy external storage on application tag
        if "android:requestLegacyExternalStorage" not in content:
            content = content.replace("<application", '<application\n        android:requestLegacyExternalStorage="true"')

        with open(manifest_path, "w", encoding="utf-8") as f:
            f.write(content)

        print(f"Successfully patched {manifest_path} with storage & notification permissions!")
    return True

if __name__ == "__main__":
    patch_android_manifest()
