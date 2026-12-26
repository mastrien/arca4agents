import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/main.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

class _FakeArcaAppStore extends ArcaStore {
  final List<ThemeMode> changes = [];

  _FakeArcaAppStore() {
    board = Board.fromJson({
      'today': '2026-12-14',
      'shelf': [],
      'cart': [],
      'done': [],
      'sessions': [],
      'suggestions': [],
      'projects': [],
      'window_minutes': 10,
    });
  }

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

  test('ArcaStore.setThemeMode reverte tema quando a persistencia falha', () async {
    final store = ArcaStore()..themeMode = ThemeMode.light;
    await store.setThemeMode(ThemeMode.dark);

    expect(store.themeMode, ThemeMode.light);
    expect(store.error, isNotNull);
  });

  testWidgets('ArcaApp alterna entre Claro, Escuro e Sistema pela tela Mais', (tester) async {
    // Tela alta: a lista só monta o que aparece, e "Aparência" não é a primeira seção.
    tester.view.physicalSize = const Size(800 * 3, 1600 * 3);
    tester.view.devicePixelRatio = 3;
    addTearDown(tester.view.reset);
    final store = _FakeArcaAppStore();

    tester.platformDispatcher.platformBrightnessTestValue = Brightness.light;
    addTearDown(() => tester.platformDispatcher.clearPlatformBrightnessTestValue());

    await tester.pumpWidget(ArcaApp(store: store));
    await tester.pumpAndSettle();

    await tester.tap(find.text('Mais'));
    await tester.pumpAndSettle();

    Brightness currentBrightness() => Theme.of(tester.element(find.byType(MoreScreen))).brightness;
    expect(currentBrightness(), Brightness.light);

    await tester.tap(find.text('Escuro'));
    await tester.pumpAndSettle();
    expect(store.themeMode, ThemeMode.dark);
    expect(currentBrightness(), Brightness.dark);

    tester.platformDispatcher.platformBrightnessTestValue = Brightness.dark;
    await tester.tap(find.text('Claro'));
    await tester.pumpAndSettle();
    expect(store.themeMode, ThemeMode.light);
    expect(currentBrightness(), Brightness.light);

    await tester.tap(find.text('Sistema'));
    await tester.pumpAndSettle();
    expect(store.themeMode, ThemeMode.system);
    expect(currentBrightness(), Brightness.dark);

    tester.platformDispatcher.platformBrightnessTestValue = Brightness.light;
    await tester.pumpAndSettle();
    expect(currentBrightness(), Brightness.light);

    expect(store.changes, [ThemeMode.dark, ThemeMode.light, ThemeMode.system]);
    expect(tester.takeException(), isNull);
  });
}
