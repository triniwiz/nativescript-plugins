# Getting started

All plugins are published to npm under the `@triniwiz` scope and work with any NativeScript 8+ app. Some newer packages need a newer runtime, and each plugin page lists its requirements.

## Install a plugin

```bash
npm install @triniwiz/nativescript-pager
```

Plugins that ship native code (CocoaPods, Swift Package Manager, Gradle dependencies or prebuilt frameworks) are linked when the app is built. After adding or upgrading a plugin, clean once so the native projects are regenerated:

```bash
ns clean
ns run ios     # or: ns run android
```

## Import it

Each package exposes a single entry point. The CLI picks the right platform implementation (`index.ios`, `index.android`, …) at build time, so you always import the package name:

```ts
import { Pager } from '@triniwiz/nativescript-pager';
```

## Use a view in XML

View plugins are registered in XML with a namespace prefix:

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:pager="@triniwiz/nativescript-pager">
  <pager:Pager items="{{ items }}" height="240">
    <pager:Pager.itemTemplate>
      <Label text="{{ title }}" />
    </pager:Pager.itemTemplate>
  </pager:Pager>
</Page>
```

Using Angular, Vue, React or Svelte? See [Using with frameworks](./frameworks).

## Platform setup

Many plugins wrap a third-party SDK that needs a key, a permission string or a manifest entry. Look for the **Installation** section on each plugin page. The usual places are:

| Platform | File |
| --- | --- |
| iOS | `App_Resources/iOS/Info.plist` |
| iOS | `App_Resources/iOS/app.entitlements` |
| iOS | `App_Resources/iOS/build.xcconfig` |
| Android | `App_Resources/Android/src/main/AndroidManifest.xml` |
| Android | `App_Resources/Android/app.gradle` |

## Next steps

- [Browse all plugins](/api-reference/)
- [Troubleshooting](./troubleshooting)
