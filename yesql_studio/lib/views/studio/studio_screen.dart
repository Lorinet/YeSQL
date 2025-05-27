import 'package:flutter/material.dart';
import 'package:flutter_resizable_container/flutter_resizable_container.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:window_manager/window_manager.dart';
import 'package:yesql_studio/app/colors.dart';
import 'package:yesql_studio/app/fonts.dart';
import 'package:yesql_studio/app/router.dart';
import 'package:yesql_studio/ui/button.dart';
import 'package:yesql_studio/views/studio/toolbar.dart';

import '../../data/server.dart';
import '../../riverpods/server_provider.dart';
import '../../ui/spacer.dart';

class StudioScreen extends ConsumerStatefulWidget {
  const StudioScreen({super.key});

  @override
  ConsumerState<StudioScreen> createState() => _StudioScreenState();
}

class _StudioScreenState extends ConsumerState<StudioScreen> {
  @override
  void initState() {
    super.initState();
    windowManager.maximize();
  }

  @override
  Widget build(BuildContext context) {
    var server = ref.watch(serverProvider);
    if(server.server == null) {
      return Center(child: CircularProgressIndicator());
    }
    return Scaffold(
      appBar: Toolbar(server: server.server!),
      body: ResizableContainer(
        direction: Axis.horizontal,
        children: [
          ResizableChild(
            size: ResizableSize.pixels(400),
            divider: ResizableDivider(
              thickness: 2,
              color: AppColors.disabled,
              padding: 4,
            ),
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [Text("Tables", style: AppFonts.subtitle)],
              ),
            ),
          ),
          ResizableChild(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [Text("Code", style: AppFonts.subtitle)],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
