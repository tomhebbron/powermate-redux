// x64 ABI adapters for WDF's versioned dispatch table and inline initializers.
#include <ntddk.h>
#include <wdf.h>
#include <usb.h>
#include <usbdlib.h>
#include <wdfusb.h>

DRIVER_INITIALIZE DriverEntry;
EVT_WDF_DRIVER_DEVICE_ADD PmAdd;
EVT_WDF_DEVICE_PREPARE_HARDWARE PmPrepare;
EVT_WDF_IO_QUEUE_IO_DEVICE_CONTROL PmIo;
static const GUID interfaceId = {0x8c01b3b6,0x567c,0x4c0e,{0x96,0x78,0x9a,0xe9,0x8e,0x55,0x45,0x91}};
typedef struct {
    WDFUSBDEVICE usb;
    WDFUSBPIPE pipe;
    USB_DEVICE_DESCRIPTOR descriptor;
    UCHAR config[512];
    USHORT length, packet;
} PM_CONTEXT;
C_ASSERT(FIELD_OFFSET(PM_CONTEXT, length)==546);
WDF_DECLARE_CONTEXT_TYPE_WITH_NAME(PM_CONTEXT, GetContext)

NTSTATUS pm_driver(PDRIVER_OBJECT driver, PUNICODE_STRING path) {
    WDF_DRIVER_CONFIG cfg;
    WDF_DRIVER_CONFIG_INIT(&cfg,PmAdd);
    return WdfDriverCreate(driver,path,WDF_NO_OBJECT_ATTRIBUTES,&cfg,WDF_NO_HANDLE);
}
NTSTATUS pm_create(PWDFDEVICE_INIT init) {
    WDFDEVICE device;
    WDF_OBJECT_ATTRIBUTES attrs;
    WDF_PNPPOWER_EVENT_CALLBACKS pnp;
    WDF_IO_QUEUE_CONFIG queue;
    WDF_PNPPOWER_EVENT_CALLBACKS_INIT(&pnp);
    pnp.EvtDevicePrepareHardware=PmPrepare;
    WdfDeviceInitSetPnpPowerEventCallbacks(init,&pnp);
    WdfDeviceInitSetDeviceType(init,0x8337);
    WdfDeviceInitSetExclusive(init,TRUE);
    WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&attrs,PM_CONTEXT);
    attrs.ExecutionLevel=WdfExecutionLevelPassive;
    NTSTATUS status=WdfDeviceCreate(&init,&attrs,&device);
    if(!NT_SUCCESS(status))return status;
    status=WdfDeviceCreateDeviceInterface(device,&interfaceId,NULL);
    if(!NT_SUCCESS(status))return status;
    WDF_IO_QUEUE_CONFIG_INIT_DEFAULT_QUEUE(&queue,WdfIoQueueDispatchSequential);
    queue.EvtIoDeviceControl=PmIo;
    queue.PowerManaged=WdfTrue;
    return WdfIoQueueCreate(device,&queue,WDF_NO_OBJECT_ATTRIBUTES,WDF_NO_HANDLE);
}
PM_CONTEXT* pm_context(WDFDEVICE d){return GetContext(d);}
WDFDEVICE pm_queue_device(WDFQUEUE q){return WdfIoQueueGetDevice(q);}
NTSTATUS pm_connect(PM_CONTEXT* c,WDFDEVICE d) {
    if(!c->usb) {
        WDF_USB_DEVICE_CREATE_CONFIG cfg;
        WDF_USB_DEVICE_CREATE_CONFIG_INIT(&cfg,USBD_CLIENT_CONTRACT_VERSION_602);
        NTSTATUS status=WdfUsbTargetDeviceCreateWithParameters(d,&cfg,WDF_NO_OBJECT_ATTRIBUTES,&c->usb);
        if(!NT_SUCCESS(status))return status;
    }
    WdfUsbTargetDeviceGetDeviceDescriptor(c->usb,&c->descriptor);
    c->length=sizeof(c->config);
    return WdfUsbTargetDeviceRetrieveConfigDescriptor(c->usb,(PUSB_CONFIGURATION_DESCRIPTOR)c->config,&c->length);
}
NTSTATUS pm_select(PM_CONTEXT* c) {
    WDF_USB_DEVICE_SELECT_CONFIG_PARAMS cfg;
    WDF_USB_DEVICE_SELECT_CONFIG_PARAMS_INIT_SINGLE_INTERFACE(&cfg);
    NTSTATUS status=WdfUsbTargetDeviceSelectConfig(c->usb,WDF_NO_OBJECT_ATTRIBUTES,&cfg);
    if(!NT_SUCCESS(status))return status;
    WDF_USB_PIPE_INFORMATION info;
    WDF_USB_PIPE_INFORMATION_INIT(&info);
    c->pipe=WdfUsbInterfaceGetConfiguredPipe(cfg.Types.SingleInterface.ConfiguredUsbInterface,0,&info);
    if(!c->pipe || info.EndpointAddress!=0x81 || info.PipeType!=WdfUsbPipeTypeInterrupt)return STATUS_NOT_SUPPORTED;
    c->packet=info.MaximumPacketSize;
    return STATUS_SUCCESS;
}
NTSTATUS pm_buffer(WDFREQUEST r,UCHAR input,SIZE_T n,PVOID* p) {
    return input?WdfRequestRetrieveInputBuffer(r,n,p,NULL):WdfRequestRetrieveOutputBuffer(r,n,p,NULL);
}
NTSTATUS pm_read(PM_CONTEXT* c,PVOID out,ULONG* n) {
    WDF_MEMORY_DESCRIPTOR mem;
    WDF_MEMORY_DESCRIPTOR_INIT_BUFFER(&mem,out,c->packet);
    WDF_REQUEST_SEND_OPTIONS opts;
    WDF_REQUEST_SEND_OPTIONS_INIT(&opts,WDF_REQUEST_SEND_OPTION_TIMEOUT);
    WDF_REQUEST_SEND_OPTIONS_SET_TIMEOUT(&opts,WDF_REL_TIMEOUT_IN_MS(40));
    return WdfUsbTargetPipeReadSynchronously(c->pipe,NULL,&opts,&mem,n);
}
NTSTATUS pm_light(PM_CONTEXT* c,const UCHAR* setup) {
    WDF_USB_CONTROL_SETUP_PACKET packet;
    C_ASSERT(sizeof(packet)==8);
    RtlCopyMemory(&packet,setup,sizeof(packet));
    WDF_REQUEST_SEND_OPTIONS opts;
    WDF_REQUEST_SEND_OPTIONS_INIT(&opts,WDF_REQUEST_SEND_OPTION_TIMEOUT);
    WDF_REQUEST_SEND_OPTIONS_SET_TIMEOUT(&opts,WDF_REL_TIMEOUT_IN_MS(500));
    return WdfUsbTargetDeviceSendControlTransferSynchronously(c->usb,NULL,&opts,&packet,NULL,NULL);
}
void pm_complete(WDFREQUEST request,NTSTATUS status,SIZE_T n){
    WdfRequestCompleteWithInformation(request,status,n);
}
DECLSPEC_NORETURN void pm_fatal(void){ __fastfail(FAST_FAIL_FATAL_APP_EXIT); }
