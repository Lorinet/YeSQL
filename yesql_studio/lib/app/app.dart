import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:yesql_studio/app/router.dart';

import 'colors.dart';

final GlobalKey<NavigatorState> navigatorKey = GlobalKey<NavigatorState>();
final RouteObserver<PageRoute> routeObserver = RouteObserver<PageRoute>();

class YeSQLStudioApp extends StatefulWidget {
  const YeSQLStudioApp({super.key});

  @override
  State<StatefulWidget> createState() => _YeSQLStudioAppState();
}

class _YeSQLStudioAppState extends State<YeSQLStudioApp> {
  @override
  Widget build(BuildContext context) {
    WidgetsFlutterBinding.ensureInitialized();
    return ProviderScope(
      child: MaterialApp(
        theme: ThemeData(
          fontFamily: 'InterTight',
          colorScheme: ColorScheme.fromSeed(seedColor: AppColors.green, brightness: Brightness.light),
          scaffoldBackgroundColor: AppColors.background,
          useMaterial3: true,
        ),
        title: "YeSQL Studio",
        initialRoute: '/',
        navigatorObservers: [routeObserver],
        navigatorKey: navigatorKey,
        onGenerateRoute: AppRouter.generateRoute,
      ),
    );
  }
}
