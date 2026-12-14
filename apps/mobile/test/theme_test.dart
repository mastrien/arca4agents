import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

class _FakeThemeStore extends ArcaStore {
  final List<ThemeMode> changes = [];

  @override
  Future<void> setThemeMode(ThemeMode mode) async {
    if (themeMode == mode) return;
    themeMode = mode;
    changes.add(mode);
    notifyListeners();
  }
}

void main() {
  test('parseThemeMode e themeModeToWire normalizam valores', () {
    expect(parseThemeMode('light'), ThemeMode.light);
    expect(parseThemeMode(' DARK '), ThemeMode.dark);
    expect(parseThemeMode('system'), ThemeMode.system);
    expect(parseThemeMode('desconhecido'), ThemeMode.system);
    expect(parseThemeMode(null), ThemeMode.system);

    expect(themeModeToWire(ThemeMode.light), 'light');
    expect(themeModeToWire(ThemeMode.dark), 'dark');
    expect(themeModeToWire(ThemeMode.system), 'system');
  });

  testWidgets('MoreScreen alterna entre Claro, Escuro e Sistema no MaterialApp', (tester) async {
    final store = _FakeThemeStore();
    Brightness? observedBrightness;

    await tester.pumpWidget(
      ListenableBuilder(
        listenable: store,
        builder: (context, _) => MaterialApp(
          theme: arcaTheme(Brightness.light),
          darkTheme: arcaTheme(Brightness.dark),
          themeMode: store.themeMode,
          home: Scaffold(
            body: Builder(
              builder: (innerContext) {
                observedBrightness = Theme.of(innerContext).brightness;
                return MoreScreen(store: store);
              },
            ),
          ),
        ),
      ),
    );

    tester.platformDispatcher.platformBrightnessTestValue = Brightness.light;
    await tester.pumpAndSettle();
    expect(observedBrightness, Brightness.light);

    await tester.tap(find.text('Escuro'));
    await tester.pumpAndSettle();
    expect(store.themeMode, ThemeMode.dark);
    expect(observedBrightness, Brightness.dark);

    tester.platformDispatcher.platformBrightnessTestValue = Brightness.dark;
    await tester.tap(find.text('Claro'));
    await tester.pumpAndSettle();
    expect(store.themeMode, ThemeMode.light);
    expect(observedBrightness, Brightness.light);

    await tester.tap(find.text('Sistema'));
    await tester.pumpAndSettle();
    expect(store.themeMode, ThemeMode.system);
    expect(observedBrightness, Brightness.dark);

    tester.platformDispatcher.platformBrightnessTestValue = Brightness.light;
    await tester.pumpAndSettle();
    expect(observedBrightness, Brightness.light);

    expect(store.changes, [ThemeMode.dark, ThemeMode.light, ThemeMode.system]);
    expect(tester.takeException(), isNull);
  });
}
