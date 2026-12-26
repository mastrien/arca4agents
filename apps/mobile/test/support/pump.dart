import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/theme.dart';

/// Uma tela alta, para os formulários caberem inteiros.
void useTallScreen(WidgetTester tester) {
  tester.view.physicalSize = const Size(800, 2000);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
}

Future<void> pumpScreen(WidgetTester tester, Widget child, {Brightness brightness = Brightness.light}) =>
    tester.pumpWidget(MaterialApp(theme: arcaTheme(brightness), home: Scaffold(body: child)));

/// Mostra um botão que chama `open` e toca nele, para abrir folhas e diálogos.
Future<void> openFrom(WidgetTester tester, void Function(BuildContext context) open) async {
  await pumpScreen(tester, Builder(builder: (context) => TextButton(onPressed: () => open(context), child: const Text('abrir'))));
  await tester.tap(find.text('abrir'));
  await tester.pumpAndSettle();
}

Future<void> tapText(WidgetTester tester, String text) async {
  await tester.tap(find.text(text));
  await tester.pumpAndSettle();
}

Future<void> fillField(WidgetTester tester, String label, String text) async {
  await tester.enterText(find.widgetWithText(TextField, label), text);
  await tester.pump();
}
