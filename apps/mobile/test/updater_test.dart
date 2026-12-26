import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/updater.dart';

void main() {
  test('compara as versões por número, sem o sufixo', () {
    expect(isNewer('1.10.0', '1.9.3'), isTrue);
    expect(isNewer('0.16.1', '0.16.0'), isTrue);
    expect(isNewer('0.16', '0.16.0'), isFalse);
    expect(isNewer('0.15.9', '0.16.0'), isFalse);
    expect(isNewer('1.0.0-beta', '1.0.0'), isFalse);
  });
}
