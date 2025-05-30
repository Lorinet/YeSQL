import 'package:flutter/material.dart';
import 'package:flutter_code_editor/flutter_code_editor.dart';
import 'package:flutter_highlight/themes/arduino-light.dart';
import 'package:flutter_highlight/themes/dracula.dart';
import 'package:flutter_resizable_container/flutter_resizable_container.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:highlight/languages/haskell.dart';
import 'package:highlight/languages/java.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:tabbed_view/tabbed_view.dart';
import 'package:two_dimensional_scrollables/two_dimensional_scrollables.dart';
import 'package:window_manager/window_manager.dart';
import 'package:yesql_studio/app/colors.dart';
import 'package:yesql_studio/app/data_interop.dart';
import 'package:yesql_studio/app/fonts.dart';
import 'package:yesql_studio/app/router.dart';
import 'package:yesql_studio/app/yesqlang.dart';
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
  final TabbedViewController tabbedViewController = TabbedViewController([
    TabData(text: "Tab 1", leading: codeTabIcon, content: codePage()),
    TabData(text: "Tab 2", leading: dataTabIcon),
  ]);

  @override
  void initState() {
    super.initState();
    windowManager.maximize();
  }
/*
  static Widget dataPage() => StatefulBuilder(builder: (context, setState) {
    return TableView.builder(columnBuilder: TableSpanBuilder(),)
  });*/

  static Widget codePage() => StatefulBuilder(
    builder: (context, setState) {
      CodeController codeController = CodeController(
        language: yesql,
        text: """
[
    delete_database "students"
    create_database "students"
    use_database "students"
    create_table ("Schools", (integer id >>= key >>= autoincrement, string name))
    create_table ("Parents", (integer id >>= key >>= autoincrement, string name))
    create_table ("Students", (integer id >>= key >>= autoincrement, string name, integer idSchool >>= reference ("Schools", "id")))
    create_table ("StudentsParents", (integer idStudent >>= reference ("Students", "id"), integer idParent >>= reference ("Parents", "id")))
    write_transaction

    let integer n = 100000

    let integer i = 0
    while (i < n) |=> [
        insert ("Schools", ("name": random_name))
        insert ("Parents", ("name": random_name))
        message ("Inserted school + parent: " + i)
        i = i + 1
    ]

    i = 0
    while (i < n) |=> [
        let integer sch = random (0, n)
        let integer par = random (0, n)
        insert ("Students", ("name": random_name, "idSchool": sch))
        insert ("StudentsParents", ("idStudent": i, "idParent": par))
        message ("Inserted student + parent link: " + i)
        i = i + 1
    ]
    commit

    message "Done"
]
go

use_database "screws"
"Screws" >>= select >>= join ("Manufacturers", ("name") -> id == Screws.manufacturer) >>= reduce (("Manufacturers.name") -> (Screws.price >>= maximum, Screws.id >>= count, Screws.price >>= average)) >>= join ("Client", (("name") -> budget > Screws.price.maximum)) >>= collect
go

      """,
      );
      return Column(
        children: [
          Container(
            decoration: const BoxDecoration(color: AppColors.backgroundPopup),
            padding: const EdgeInsets.all(8),
            child: Row(
              children: [
                Button(
                  onPressed: () {
                    /*String selection = codeController.code.text.substring(codeController.selection.baseOffset, codeController.selection.extentOffset);
                    debugPrint(selection);*/
                    debugPrint(DataInterop.decodeTestRows().toString());
                  },
                  variant: ButtonVariant.toolbarButton,
                  width: 22,
                  height: 22,
                  icon: PhosphorIcon(
                    PhosphorIconsBold.play,
                    color: AppColors.green,
                    size: 22,
                  ),
                ),
              ],
            ),
          ),
          Expanded(
            child: CodeTheme(
              data: CodeThemeData(styles: yesqlCodeTheme),
              child: SingleChildScrollView(
                child: CodeField(
                  controller: codeController,
                  textStyle: const TextStyle(
                    fontFamily: "FiraCode",
                    fontSize: 16,
                  ),
                  lineNumberStyle: GutterStyle(
                    textStyle: const TextStyle(
                      fontFamily: "FiraCode",
                      fontSize: 16,
                      height: 1.5,
                    ),
                  ),
                  wrap: true,
                ),
              ),
            ),
          ),
        ],
      );
    },
  );

  static Widget tabIcon(IconData icon) => Padding(
    padding: const EdgeInsets.only(right: 4),
    child: PhosphorIcon(icon, color: Colors.white, size: 18),
  );

  static Widget? codeTabIcon(BuildContext context, TabStatus status) =>
      tabIcon(PhosphorIconsBold.code);

  static Widget? dataTabIcon(BuildContext context, TabStatus status) =>
      tabIcon(PhosphorIconsBold.table);

  TabbedViewThemeData tabTheme() {
    TabbedViewThemeData theme = TabbedViewThemeData.classic();
    theme.tab.padding = EdgeInsets.only(left: 10, right: 6, top: 4, bottom: 4);
    theme.tab.margin = EdgeInsets.only(top: 10);
    theme.tab.decoration = BoxDecoration(border: Border());
    theme.tab.highlightedStatus.decoration = BoxDecoration(
      color: AppColors.hoverGreen,
      border: null,
    );
    theme.tab.highlightedStatus.innerBottomBorder = null;
    theme.tab.highlightedStatus.innerTopBorder = null;
    theme.tab.highlightedStatus.decoration = const BoxDecoration(
      color: AppColors.hoverGreen,
    );
    theme.tab.innerBottomBorder = null;
    theme.tab.innerTopBorder = null;
    theme.tab.textStyle = const TextStyle(color: Colors.white, fontSize: 16);
    theme.tab.selectedStatus.padding = EdgeInsets.only(
      left: 10,
      right: 6,
      top: 4,
      bottom: 4,
    );
    theme.tab.selectedStatus.decoration = BoxDecoration(
      color: AppColors.orange,
    );
    theme.tab.selectedStatus.fontColor = Colors.white;
    theme.tab.selectedStatus.hoverButtonBackground = BoxDecoration(
      color: AppColors.hoverOrange,
    );
    theme.tab.selectedStatus.normalButtonColor = Colors.white;
    theme.tab.selectedStatus.hoverButtonColor = Colors.white;
    theme.tab.selectedStatus.hoverButtonColor = Colors.white;
    theme.tab.buttonIconSize = 20;
    theme.tab.buttonsOffset = 10;
    theme.contentArea.padding = EdgeInsets.zero;
    theme.contentArea.decoration = BoxDecoration();
    theme.tabsArea.buttonsAreaPadding = EdgeInsets.zero;
    theme.tabsArea.buttonsAreaPadding = EdgeInsets.zero;
    theme.tabsArea.color = AppColors.darkGreen;
    theme.contentArea.decoration = BoxDecoration(
      border: Border(right: BorderSide(width: 10, color: AppColors.darkGreen)),
    );
    return theme;
  }

  @override
  Widget build(BuildContext context) {
    var server = ref.watch(serverProvider);
    if (server.server == null) {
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
              thickness: 10,
              color: AppColors.darkGreen,
            ),
            child: Container(
              decoration: const BoxDecoration(
                border: Border(
                  bottom: BorderSide(width: 10, color: AppColors.darkGreen),
                  top: BorderSide(width: 10, color: AppColors.darkGreen),
                  left: BorderSide(width: 10, color: AppColors.darkGreen),
                ),
              ),
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [Text("Tables", style: AppFonts.subtitle)],
              ),
            ),
          ),
          ResizableChild(
            divider: ResizableDivider(thickness: 8, color: AppColors.darkGreen),
            child: TabbedViewTheme(
              data: tabTheme(),
              child: ResizableContainer(
                direction: Axis.vertical,
                children: [
                  ResizableChild(
                    divider: ResizableDivider(
                      thickness: 10,
                      color: AppColors.darkGreen,
                    ),
                    child: TabbedView(controller: tabbedViewController),
                  ),
                  ResizableChild(
                    size: ResizableSize.pixels(400),
                    child: Container(
                      decoration: const BoxDecoration(
                        border: Border(
                          bottom: BorderSide(
                            width: 10,
                            color: AppColors.darkGreen,
                          ),
                          right: BorderSide(
                            width: 10,
                            color: AppColors.darkGreen,
                          ),
                        ),
                      ),
                      padding: const EdgeInsets.all(16),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [Text("Tables", style: AppFonts.subtitle)],
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
